"""Read-only scenario validation and reproducibility metadata. A scenario is a timed sequence of
presses, waits and screenshots: there are no picture references to check (owner, 2026-12-04)."""
import hashlib
import math
from pathlib import Path

import play_host
import play_steps
import play_supervise

__all__ = ['IMAGE', 'lift', 'sha256', 'unsupported']
IMAGE = play_host.image('lift-image')


def sha256(path):
    value = hashlib.sha256()
    with open(path, 'rb') as stream:
        while block := stream.read(1 << 22):
            value.update(block)
    return value.hexdigest()


def lift(arguments, scenario, source):
    """Why the run must not start, or None. Reads only."""
    if arguments.real_save:
        return '--real-save is refused: a test run keeps its saves in its own folder'
    why = unsupported(arguments, scenario)
    if why:
        return why
    image = Path(source) / IMAGE
    if not image.is_file():
        return 'no %s in %s' % (IMAGE, source)
    wanted = getattr(arguments, 'image_sha256', None) or scenario.get('image_sha256')
    if wanted and sha256(image) != wanted:
        return 'the image is not the one wanted (%s)' % wanted
    try:
        play_steps.expand(scenario['steps'])
    except ValueError as error:
        return 'scenario steps: %s' % error
    return None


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
    if any(key in scenario for key in ('save_snapshot', 'snapshot_sha256')):
        return 'scenario snapshots are refused; use --save-snapshot and --snapshot-sha256'
    if scenario.get('save') or scenario.get('save_seed'):
        return 'scenario saves are refused; use explicit --save-seed RUN for lift'
    snapshot = getattr(arguments, 'save_snapshot', None)
    digest = getattr(arguments, 'snapshot_sha256', None)
    if (snapshot is None) != (digest is None):
        return '--save-snapshot and --snapshot-sha256 are required together'
    if snapshot is not None:
        if scenario['backend'] != 'lift' or getattr(arguments, 'save_seed', None) is not None:
            return '--save-snapshot requires lift without --save-seed'
    elif scenario.get('requires_snapshot'):
        return 'this probe requires --save-snapshot and --snapshot-sha256'
    if getattr(arguments, 'save_seed', None) is not None and scenario['backend'] != 'lift':
        return '--save-seed requires lift'
    if any(step.startswith('replay ') for step, _ in play_steps.expand(scenario['steps'])):
        return 'replay is unavailable for backend %s' % scenario['backend']
    seconds = getattr(arguments, 'seconds', None)
    if seconds is None:
        seconds = scenario['seconds']
    if not math.isfinite(seconds) or seconds <= 0:
        return 'scenario seconds must be finite and positive'
    probe = getattr(arguments, 'scenario', None) == 'fl60-source-probe'
    if probe != scenario.get('source_probe', False):
        return 'source diagnostic requires the named source probe'
    modes = ('PSXRS_DRAW_LRU', 'PSXRS_DIAG_DRAW_REPLAY')
    if not probe and any(item.partition('=')[0].upper() in modes
                         for item in [*scenario.get('env', []), *getattr(arguments, 'env', [])]):
        return 'indexed draw or replay requires the named source probe'
    if probe or any(step.split()[0] in ('checkpoint', 'scout-neon')
                    for step, _ in play_steps.expand(scenario['steps'])):
        expected = ['PSXRS_DIAG_PAD_READS=1']
        if probe:
            expected.append('PSXRS_DIAG_SOURCE_MISS=1')
            for mode in modes:
                if arguments.env == [*expected, mode + '=1', 'PSXRS_GPU_BUS=02']:
                    expected.append(mode + '=1')
                    break
            if scenario.get('env') != ['PSXRS_VULKAN=1', 'PSXRS_LIFT_PROGRESS=1',
                                       'PSXRS_LIFT_WHERE=10'] or not scenario.get('frames'):
                return 'source probe requires standard lift environment and frame rows'
        if (not play_supervise.enabled() or play_supervise.discovering()
                or scenario['backend'] != 'lift' or snapshot is None or seconds > 360
                or getattr(arguments, 'bus', None) != '02'
                or arguments.env != [*expected, 'PSXRS_GPU_BUS=02']):
            return 'scout requires supervised lift, pinned snapshot, bus 02 and pad reads'
    return None
