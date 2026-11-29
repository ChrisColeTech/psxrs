"""Scenario screenshot route references, retaining nxrs's checkpoint/check grammar."""
import json
from pathlib import Path

import play_png

CHECKPOINTS = Path(__file__).resolve().parent / 'checkpoints.json'
OFF_ROUTE_HIST = 0.3


def spec(value):
    if isinstance(value, str):
        return dict(about=value)
    if value.get('regions'):
        raise ValueError('region route checks require game rendering and are unavailable for shell scenarios')
    return dict(about=value.get('about', ''))


def shot_name(path):
    return Path(path).stem.split('-', 1)[-1]


def load():
    if not CHECKPOINTS.exists():
        return {}
    return json.loads(CHECKPOINTS.read_text(encoding='utf-8'))


def record(folder, scenario, checks):
    folder = Path(folder)
    references = load()
    mine = references.setdefault(scenario, {})
    stored = []
    for path in sorted(folder.glob('[0-9][0-9]-*.png')):
        name = shot_name(path)
        if name not in checks:
            continue
        signature = play_png.signature(path)
        if signature:
            mine[name] = dict(about=spec(checks[name])['about'], run=folder.name,
                              shot=path.name, **signature)
            stored.append(name)
    CHECKPOINTS.write_text(json.dumps(references, indent=1) + '\n', encoding='utf-8')
    return stored


def check(folder, scenario, checks, shots):
    references = load().get(scenario, {})
    result = []
    for path in shots:
        name = shot_name(path)
        if name not in checks:
            continue
        declared = spec(checks[name])
        reference = references.get(name)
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
