"""Lift only: restore a completed test run into a new, disposable sibling."""
import json
import re
import shutil
import stat
from pathlib import Path

from play_preflight import sha256

RUNS = Path(__file__).resolve().parents[1] / 'build' / 'play'
RUN = re.compile(r'[0-9]{8}-[0-9]{6}-[a-zA-Z0-9_-]+')
MARKER = 'psxrs-test-run.txt'
TEXT = b"A psxrs test run's folder: its settings, logs, saves and data.\n"


def directory(path):
    info = path.lstat()
    if getattr(info, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        raise ValueError(f'reparse point: {path}')
    if stat.S_ISDIR(info.st_mode):
        return True
    if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1:
        raise ValueError(f'not a private regular file or directory: {path}')
    return False


def metadata(path):
    if directory(path):
        raise ValueError(f'expected file: {path}')
    value = json.loads(path.read_bytes())
    if not isinstance(value, dict):
        raise ValueError(f'expected object: {path}')
    return value


def inventory(game, title):
    """Hash the entire title, including slot metadata. Reject mixed trees, never merge."""
    root = game / 'savedata'
    for component in ('10000000', title):
        if not directory(root) or [p.name for p in root.iterdir()] != [component]:
            raise ValueError(f'expected only {component} under {root}')
        root /= component
    if not directory(root):
        raise ValueError(f'not a title directory: {root}')
    pending, entries, payload = [root], {}, False
    while pending:
        for path in pending.pop().iterdir():
            relative = path.relative_to(game)
            if directory(path):
                entries[relative] = None
                pending.append(path)
            else:
                entries[relative] = sha256(path)
                if 'sce_sys' not in relative.parts and path.stat().st_size:
                    payload = True
    if not payload:
        raise ValueError(f'no save payload: {root}')
    return entries


def read_marker(game):
    marker = game / MARKER
    if not directory(marker):
        content = marker.read_bytes()
        if content == TEXT:
            return content
    raise ValueError(f'invalid marker: {marker}')


def prepare(arguments, folder, source, discovery):
    seed = getattr(arguments, 'save_seed', None)
    if seed is None:
        return None
    try:
        if (discovery or not RUN.fullmatch(seed) or folder.parent != RUNS
                or not RUN.fullmatch(folder.name)):
            raise ValueError('expected local run names outside cache discovery')
        prior = RUNS / seed
        game = prior / 'game'
        for parent in (*reversed(game.parents), game):
            if not directory(parent):
                raise ValueError(f'not a run directory: {parent}')
        manifest = metadata(Path(source) / 'manifest.json')
        title = manifest.get('title_id')
        if manifest.get('backend') != 'lift' or not re.fullmatch('[A-Z]{4}[0-9]{5}', title or ''):
            raise ValueError('invalid lift package title')
        result = metadata(prior / 'result.json')
        if (metadata(prior / 'run.json').get('backend') != 'lift'
                or result.get('success') is not True or result.get('exit_code') != 0):
            raise ValueError('expected a successful completed lift run')
        if not directory(game / 'data') or not directory(game / 'data' / title):
            raise ValueError(f'expected test storage for {title}')
        read_marker(game)
        return game, title, inventory(game, title)
    except (OSError, ValueError, TypeError) as error:
        raise SystemExit(f'--save-seed: {error}: nothing was started') from error


def restore(plan, folder):
    if plan is None:
        return {'save_origin': 'fresh isolated run root'}
    game, title, entries = plan
    target = folder / 'game'
    try:
        target.mkdir()
        (target / 'savedata' / '10000000' / title).mkdir(parents=True)
        for relative, digest in entries.items():
            if digest is None:
                (target / relative).mkdir()
            else:
                with (game / relative).open('rb') as src, (target / relative).open('xb') as dst:
                    shutil.copyfileobj(src, dst)
        if inventory(target, title) != entries or inventory(game, title) != entries:
            raise ValueError('save changed during copy')
        # Only a complete copy may be reopened by TestRun::open as an earlier test run.
        marker = read_marker(game)
        with (target / MARKER).open('xb') as dst:
            dst.write(marker)
        return dict(save_origin=f'isolated copy of {game.parent.name}', save_title=title,
                    save_sha256={p.as_posix(): h for p, h in entries.items() if h is not None})
    except (OSError, ValueError) as error:
        raise SystemExit(f'--save-seed: {error}: nothing was started') from error
