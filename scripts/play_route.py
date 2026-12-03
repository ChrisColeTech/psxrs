"""Scenario screenshot route references, retaining nxrs's checkpoint/check grammar."""
import json
from pathlib import Path

import play_png
import play_paths
from play_artifacts import screenshots

CHECKPOINTS = play_paths.references_root() / 'checkpoints.json'
OFF_ROUTE_HIST = 0.3


def spec(value):
    if isinstance(value, str):
        return dict(about=value)
    if value.get('regions'):
        raise ValueError('region route checks are unavailable; use explicit matched-screen routes')
    return dict(about=value.get('about', ''))


def shot_name(path):
    return Path(path).stem.split('-', 1)[-1]


def load():
    if not CHECKPOINTS.exists():
        return {}
    return json.loads(CHECKPOINTS.read_text(encoding='utf-8'))


def record(folder, scenario, checks, reviewed=False):
    if CHECKPOINTS.resolve().is_relative_to(Path(__file__).resolve().parents[1]):
        raise ValueError('checkpoint output must be in the external reference directory')
    if not reviewed:
        raise ValueError('checkpoint requires --reviewed: '
                         'independently inspect known-good captures')
    if not checks:
        raise ValueError('no declared checkpoints to record')
    folder = Path(folder).resolve()
    shots = {}
    for path, _ in screenshots(folder):
        name = shot_name(path)
        if name in checks:
            if name in shots:
                raise ValueError('ambiguous checkpoint captures: ' + name)
            shots[name] = path
    missing = sorted(set(checks) - shots.keys())
    if missing:
        raise ValueError('missing declared captures: ' + ', '.join(missing))
    references = load()
    mine = references.setdefault(scenario, {})
    stored = []
    for name, path in sorted(shots.items()):
        signature = play_png.signature(path)
        if not signature:
            raise ValueError('unreadable declared checkpoint: %s' % path)
        mine[name] = dict(about=spec(checks[name])['about'], run=folder.name,
                          shot=path.relative_to(folder).as_posix(), reviewed=True, **signature)
        stored.append(name)
    text = ',\n'.join('%s: {\n%s\n}' % (
        json.dumps(scenario_name),
        ',\n'.join(' %s: %s' % (json.dumps(shot_name), json.dumps(value, separators=(',', ':')))
                    for shot_name, value in sorted(scenario_shots.items())))
        for scenario_name, scenario_shots in sorted(references.items()))
    CHECKPOINTS.parent.mkdir(parents=True, exist_ok=True)
    stage = CHECKPOINTS.with_suffix('.json.tmp')
    stage.write_text('{\n' + text + '\n}\n', encoding='utf-8')
    stage.replace(CHECKPOINTS)
    return stored


def check(folder, scenario, checks, shots):
    references = load().get(scenario, {})
    result = []
    found = {shot_name(path) for path in shots}
    for name in sorted(set(checks) - found):
        result.append(dict(shot=name, about=spec(checks[name])['about'], off=None,
                           why='missing declared capture'))
    for path in shots:
        name = shot_name(path)
        if name not in checks:
            continue
        declared = spec(checks[name])
        reference = references.get(name)
        if reference and reference.get('reviewed') is not True:
            result.append(dict(shot=path.name, about=declared['about'], off=None,
                               why='reference lacks independent review'))
            continue
        signature = play_png.signature(path) if reference else None
        if not reference or not signature:
            result.append(dict(shot=path.name, about=declared['about'], off=None,
                               why='no reference yet' if not reference else 'unreadable'))
            continue
        histogram, thumbnail = play_png.distance(signature, reference)
        result.append(dict(shot=path.name, about=declared['about'], hist=histogram,
                           thumb=thumbnail, off=histogram > OFF_ROUTE_HIST,
                           ref='%s/%s' % (reference['run'], reference['shot'])))
    return result


def describe(result):
    return str(result.get('hist', '-'))
