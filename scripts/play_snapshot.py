"""An explicitly pinned standalone First Light snapshot, never a completed-run seed."""
import hashlib
import os
import re
from dataclasses import dataclass
from pathlib import Path

import play_save
from play_preflight import sha256

TITLE = 'CUSA00575'
SLOT = Path('savedata') / '10000000' / TITLE / 'infamousssUser0'
SIZES = {SLOT / 'dis.dat': 131072, SLOT / 'sce_sys/icon0.png': 25898,
         SLOT / 'sce_sys/param.sfo': 1596}


def private_root(path, allow_missing=False):
    # Do not resolve through a junction, even if the target happens to match the hash.
    if not path.is_absolute() or path == path.parent or '..' in path.parts:
        raise ValueError('expected an absolute private directory without traversal')
    if os.name == 'nt' and (not re.fullmatch('[A-Za-z]:', path.drive)
                            or any(':' in p or p.endswith((' ', '.')) for p in path.parts[1:])):
        raise ValueError('expected a local drive path without aliases or streams')
    for parent in (*reversed(path.parents), path):
        try:
            if not play_save.directory(parent):
                raise ValueError(f'not a directory: {parent}')
        except FileNotFoundError:
            if not allow_missing:
                raise
            break


def verify(root, expected):
    private_root(root)
    # Compare actual names, not WindowsPath equality (which folds case). Never descend
    # into an unexpected directory or hash an arbitrary extra file.
    files = {play_save.MARKER: len(play_save.TEXT),
             **{p.as_posix(): size for p, size in SIZES.items()}}
    dirs = {p.as_posix() for p in (SLOT / 'sce_sys', SLOT, *SLOT.parents) if p != Path('.')}
    hashes = {}
    pending = [root]
    while pending:
        for path in pending.pop().iterdir():
            name = path.relative_to(root).as_posix()
            if play_save.directory(path):
                if name not in dirs:
                    raise ValueError(f'unexpected snapshot directory: {name}')
                pending.append(path)
            elif files.get(name) != path.stat().st_size:
                raise ValueError(f'unexpected snapshot file or size: {name}')
            elif name == play_save.MARKER:
                hashes[name] = hashlib.sha256(play_save.read_marker(root)).digest()
            else:
                hashes[name] = bytes.fromhex(sha256(path))
    if hashes.keys() != files.keys():
        raise ValueError('incomplete snapshot')
    digest = hashlib.sha256()
    for name, value in sorted(hashes.items()):
        digest.update(name.encode('utf-8') + b'\0' + value)
    if digest.hexdigest() != expected:
        raise ValueError('snapshot SHA256 mismatch')
    return {SLOT: None, SLOT / 'sce_sys': None,
            **{p: hashes[p.as_posix()].hex() for p in SIZES}}


@dataclass
class Snapshot:
    root: Path
    digest: str
    folder: Path

    def restore(self):
        private_root(self.folder)
        if any(self.folder.iterdir()):
            raise ValueError('expected a fresh run directory')
        entries = verify(self.root, self.digest)
        meta = play_save.restore((self.root, TITLE, entries), self.folder)
        verify(self.folder / 'game', self.digest)
        verify(self.root, self.digest)
        return dict(meta, save_origin='isolated copy of verified snapshot',
                    snapshot_sha256=self.digest)


def requested(arguments, folder, source, discovery):
    if getattr(arguments, 'save_snapshot', None) is None:
        return None
    try:
        return prepare(arguments, folder, source, discovery)
    except (OSError, ValueError, TypeError) as error:
        raise SystemExit(f'--save-snapshot: {error}: nothing was started') from error


def prepare(arguments, folder, source, discovery):
    if (discovery or folder.parent != play_save.RUNS or not play_save.RUN.fullmatch(folder.name)
            or getattr(arguments, 'save_seed', None) is not None):
        raise ValueError('expected a local run without seed or discovery')
    digest = arguments.snapshot_sha256
    if not isinstance(digest, str) or not re.fullmatch('[0-9a-fA-F]{64}', digest):
        raise ValueError('expected 64 hexadecimal SHA256 digits')
    root = Path(arguments.save_snapshot)
    private_root(folder.parent, allow_missing=True)
    if (root.is_relative_to(folder) or folder.is_relative_to(root)
            or os.path.lexists(folder)):
        raise ValueError('expected a separate, absent run destination')
    manifest = play_save.metadata(Path(source) / 'manifest.json')
    if manifest.get('backend') != 'lift' or manifest.get('title_id') != TITLE:
        raise ValueError(f'expected lift package for {TITLE}')
    verify(root, digest.lower())
    return Snapshot(root, digest.lower(), folder)
