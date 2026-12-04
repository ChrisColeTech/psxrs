"""Read-only scenario/reference validation and reproducibility metadata."""
import hashlib
import json
import math
from pathlib import Path

import play_observe
import play_png
import play_route
import play_screens
import play_steps


def sha256(path):
    value = hashlib.sha256()
    with open(path, 'rb') as stream:
        while block := stream.read(1 << 22):
            value.update(block)
    return value.hexdigest()


def unsupported(arguments, scenario):
    requested = []
    if getattr(arguments, 'stall', None) is not None:
        requested.append('--stall')
    if getattr(arguments, 'diag', 'none') != 'none':
        requested.append('--diag')
    if getattr(arguments, 'faults', False):
        requested.append('--faults')
    if requested:
        return '%s unsupported by backend %s' % (', '.join(requested), scenario['backend'])
    if scenario.get('save') or scenario.get('save_seed'):
        return 'save-seed copying is unavailable; only fresh isolated saves are supported'
    if any(step.startswith('replay ') for step, _ in play_steps.expand(scenario['steps'])):
        return 'replay is unavailable for backend %s' % scenario['backend']
    seconds = getattr(arguments, 'seconds', None)
    if seconds is None:
        seconds = scenario['seconds']
    if not math.isfinite(seconds) or seconds <= 0:
        return 'scenario seconds must be finite and positive'
    return None


def external(path):
    path = Path(path).resolve()
    root = Path(__file__).resolve().parents[1]
    if path.is_relative_to(root):
        raise ValueError('input reference must be outside checkout: %s' % path)
    if not path.is_file():
        raise ValueError('missing reference (inconclusive): %s' % path)
    return path


def region(box):
    if len(box) != 4 or not all(math.isfinite(x) for x in box):
        raise ValueError('reference region must have four finite coordinates')
    x, y, w, h = box
    if not (0 <= x < x+w <= 1 and 0 <= y < y+h <= 1):
        raise ValueError('reference region lies outside image')


def references(scenario, name=None):
    paths, manifests = set(), set()
    if scenario.get('route'):
        table = play_screens.config(scenario['match'], scenario['references'])
        scores = {*table['screens'], *table['parts'], *table['colours'], 'mean'}
        paths.update(table['screens'].values())
        for part in table['parts'].values():
            region(part['region'])
            if not part['refs']:
                raise ValueError('empty part references')
            paths.update(part['refs'])
        root = Path(scenario['references']).resolve()
        if any(not Path(path).resolve().is_relative_to(root) for path in paths):
            raise ValueError('screen reference escapes reference directory')
        for box in table['colours'].values():
            region(box)
        for step in scenario['route']:
            if step['screen'] not in table['screens']:
                raise ValueError('route screen has no reference: %s' % step['screen'])
            for key in ('limit', 'wait', 'settle'):
                value = step.get(key, 0)
                if not math.isfinite(value) or value < 0 or (key == 'wait' and value == 0):
                    raise ValueError('invalid route %s: %s' % (key, step['screen']))
            for text in step.get('need', []):
                match = play_screens.NEED.fullmatch(text)
                if not match or match[1] not in scores or not math.isfinite(float(match[3])):
                    raise ValueError('invalid required score: %s' % text)
            if step['press'] == 'skip':
                if not {'yes', 'no', 'yesbox', 'nobox'} <= scores:
                    raise ValueError('skip dialog references are incomplete')
                for key in ('box', 'buttons', 'margin'):
                    if not math.isfinite(scenario['dialog'][key]):
                        raise ValueError('invalid dialog ' + key)
    controlled = scenario.get('controlled') or {}
    if controlled and (controlled.get('kind') not in ('tetris', 'neptunia') or
                       controlled.get('mode', 'strict') not in ('strict', 'observation')):
        raise ValueError('unsupported controlled observer kind/mode')
    if controlled.get('mode') == 'observation' and controlled.get('kind') != 'neptunia':
        raise ValueError('observation acquisition is only supported for Neptunia')
    if controlled.get('kind') == 'neptunia':
        paths.add(controlled['tutorial_reference'])
        if controlled.get('mode') == 'observation':
            paths.add(controlled['loading_reference'])
        elif controlled.get('combat_references'):  # C2: reviewed HUD + response regions
            import play_combat
            manifest = external(controlled['combat_references'])
            if play_combat.load(manifest) is None:
                raise ValueError('strict combat requires its reviewed manifest (inconclusive)')
            data = json.loads(manifest.read_text(encoding='utf-8'))
            for check in data['hud'].values():
                image = (manifest.parent / check['file']).resolve()
                if not image.is_relative_to(manifest.parent):
                    raise ValueError('combat reference escapes manifest directory')
                paths.add(str(image))
            paths.add(str(manifest))
            manifests.add(manifest)
        else:
            manifest = external(controlled['response_references'])
            data = json.loads(manifest.read_text(encoding='utf-8'))
            required = {'hud'} | {action+suffix for action in
                       ('move_left', 'move_right', 'camera', 'attack')
                       for suffix in ('_before', '_after')}
            if data.get('reviewed') is not True or not required <= data.get('checks', {}).keys():
                raise ValueError('strict Neptunia requires reviewed HUD and all action pairs')
            for check in data['checks'].values():
                region(check['region'])
                image = (manifest.parent / check['file']).resolve()
                if not image.is_relative_to(manifest.parent):
                    raise ValueError('response reference escapes manifest directory')
                paths.add(str(image))
            paths.add(str(manifest))
            manifests.add(manifest)
    records = []
    for value in sorted(paths):
        path = external(value)
        dimensions = None
        if path not in manifests:
            image = play_png.decode(path)
            if not image:
                raise ValueError('unreadable PNG reference: %s' % path)
            dimensions = list(image[:2])
        records.append(dict(path=str(path), sha256=sha256(path), dimensions=dimensions))
    if controlled.get('kind') == 'neptunia':
        play_observe.Neptunia(controlled)  # Includes ROI, tolerance and distinct-pair checks.
    checks = scenario.get('checks', {})
    for value in checks.values():
        play_route.spec(value)
    if checks and name:
        external(play_route.CHECKPOINTS)
        stored = play_route.load().get(name, {})
        missing = sorted(set(checks) - stored.keys())
        if missing:
            raise ValueError('missing checkpoint references (inconclusive): ' + ', '.join(missing))
        for check in checks:
            entry = stored[check]
            if entry.get('reviewed') is not True:
                raise ValueError('checkpoint lacks independent review: ' + check)
            for field, size in (('hist', 64), ('thumb', 336)):
                values = entry.get(field, [])
                if len(values) != size or not all(math.isfinite(value) for value in values):
                    raise ValueError('malformed checkpoint %s/%s' % (check, field))
        records.append(dict(path=str(play_route.CHECKPOINTS),
                            sha256=sha256(play_route.CHECKPOINTS), dimensions=None))
    return records
