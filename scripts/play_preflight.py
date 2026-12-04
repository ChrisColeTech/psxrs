"""Read-only scenario validation and reproducibility metadata. A scenario is a timed sequence of
presses, waits and screenshots: there are no picture references to check (owner, 2026-12-04)."""
import hashlib
import math

import play_steps

__all__ = ['sha256', 'unsupported']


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
