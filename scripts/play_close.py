"""Window close order (G40): worker stderr plus Win32 destruction or Mac front evidence.
The close verdict is independent of the harness's runtime faults and completion checks.
"""
import json
import math
import re
from pathlib import Path

import play_progress

LINE = re.compile(r'close-order (\d+\.\d+) ([^:]+): (.*)')
DETACHED = 'presentation detached: swapchain retired'
DESTROYED = 'DestroyWindow returned'
FAILED = ('detach failed', 'present failed', 'close failed', 'destroyed false')
SURFACE = re.compile(r'surface.*failed|SURFACE_LOST|VkResult -1000000000', re.I)
FRONT = re.compile(r'\[front +(\d+\.\d+)\] (.*)')
MAC_QUIT = 'quit: control socket'
MAC_DETACHED = 'presentation detached; closing window'
SHELL_CLOSED = 'psxrs shell closed'
WORKER = ('presentation stop: new device access refused; draining the current user',
          'presentation detached: swapchain retired, surface destroyed')
MAC_FAILURE = re.compile(r'fatal:|detach failed|present failed|close failed|destroyed false|'
                         r'(?:device|surface)[ _]lost|device reset|driver reset|'
                         r'presentation close exceeded', re.I)


def read(path, failures=None):
    """The close-order steps in order, and the run's non-close-order surface error lines."""
    steps, surface = [], []
    path = Path(path)
    if not path.is_file():
        return steps, surface
    with path.open(encoding='utf-8', errors='replace') as stream:
        for number, line in enumerate(stream, 1):
            if failures is not None and MAC_FAILURE.search(line) and not failures:
                failures.append(f'{path.name}:{number}: {line.strip()[:200]}')
            if match := LINE.match(line.rstrip()):
                steps.append(dict(t=float(match[1]), thread=match[2], event=match[3]))
            elif SURFACE.search(line) and not line.startswith(play_progress.PREFIX):
                surface.append(dict(line=number, text=line.rstrip()[:300]))
    return steps, surface


def verdict(steps, surface):
    """G40 for one quit: True, False with why, or None when no close-order line exists (an
    older host, or a run that never closed its window)."""
    if not steps:
        return dict(closed=None, why='no close-order lines')
    first = lambda text: next((s['t'] for s in steps if text in s['event']), None)
    detached, destroyed = first(DETACHED), first(DESTROYED)
    failed = [s['event'] for s in steps if any(word in s['event'] for word in FAILED)]
    why = []
    if detached is None or destroyed is None:
        why.append('detach or DestroyWindow step missing')
    elif detached > destroyed:
        why.append('DestroyWindow before the presentation detached')
    if failed:
        why.append('failed steps: %s' % '; '.join(failed)[:300])
    if surface:
        why.append('surface errors: %d (first line %d)' % (len(surface), surface[0]['line']))
    return dict(closed=not why, why='; '.join(why) or 'detached before DestroyWindow, no '
                'surface error')


def mac_front(folder, failures):
    """Do not infer the platform from the machine reading a saved run."""
    mac, windows, events, sources = False, False, [], set()
    sockets = starts = 0
    for name in ('game/run.log', 'run.log', 'game/lift-run.log'):
        path = folder / name
        if not path.is_file():
            continue
        with path.open(encoding='utf-8', errors='replace') as stream:
            for number, line in enumerate(stream, 1):
                if not failures and (MAC_FAILURE.search(line) or SURFACE.search(line)):
                    failures.append(f'{name}:{number}: {line.strip()[:200]}')
                match = FRONT.fullmatch(line.rstrip())
                if not match or name == 'game/lift-run.log':
                    continue
                event = match[2]
                if event == 'psxrs shell started':
                    starts += 1
                if event.startswith('control socket:'):
                    sockets += 1
                if event.startswith(('control pipe:', 'quit: control pipe', DESTROYED,
                                     'presentation detached; destroying window')):
                    windows = True
                if event.startswith('control socket:') or event in (MAC_QUIT, MAC_DETACHED):
                    mac = True
                    sources.add(name)
                if event in (MAC_QUIT, MAC_DETACHED, SHELL_CLOSED):
                    sources.add(name)
                    events.append(dict(file=name, line=number, t=float(match[1]), event=event))
    if not mac:
        return None
    if windows or len(sources) != 1 or sockets > 1 or starts > 1:
        failures.append('mixed front logs or platforms')
    return events


def check_run(path, steps, front, failures):
    """Reject incompatible runs. The clocks have different origins, not a shared zero."""
    if not path.is_file():
        return
    try:
        result = json.loads(path.read_text(encoding='utf-8'))
        if result['exit_code'] != 0:
            failures.append('player exit is not zero')
        start, duration = float(result['spawned_unix']), float(result['seconds'])
        # The front starts after spawn and ends before process exit. The worker
        # must fit between quit and acknowledgement for some such front origin.
        # Allow rounding of front (0.01 s), worker (0.001 s) and duration (0.1 s).
        quit_at, detached, closed = (s['t'] for s in front)
        if not (math.isfinite(start) and math.isfinite(duration)
                and closed <= duration + 0.055
                and start + quit_at - 0.006 <= steps[0]['t']
                and steps[-1]['t'] <= start + duration + 0.051
                and steps[-1]['t'] <= start + duration - (closed - detached) + 0.061):
            failures.append('close timestamps outside this run')
    except (KeyError, TypeError, ValueError, OSError):
        failures.append('invalid player result')


def mac_verdict(folder, steps, front, surface, failures):
    # Both worker lines come from one thread. AppKit logs its acknowledgement only
    # after close_ready succeeds. Equal printed timestamps still require file order.
    if ([s['event'] for s in steps] != list(WORKER)
            or any(s['thread'] != 'presentation close' for s in steps)
            or steps[0]['t'] > steps[1]['t']):
        failures.append('missing, mixed or unordered Mac presentation worker steps')
    if ([s['event'] for s in front] != [MAC_QUIT, MAC_DETACHED, SHELL_CLOSED]
            or not front[0]['t'] <= front[1]['t'] <= front[2]['t']):
        failures.append('expected Mac socket quit, front detach then shell close')
    if surface:
        failures.append('surface errors: %d (first line %d)' % (len(surface), surface[0]['line']))
    if not failures and steps[1]['t'] - steps[0]['t'] > front[1]['t'] - front[0]['t'] + 0.011:
        failures.append('worker interval exceeds front quit-to-detach interval')
    if not failures:
        check_run(folder / 'result.json', steps, front, failures)
    return dict(closed=not failures, why='; '.join(failures) or
                'Mac worker detached, front acknowledged before shell close')


def summary(folder):
    folder = Path(folder)
    failures = []
    steps, surface = read(folder / 'player.out.txt', failures)
    front = mac_front(folder, failures)
    if front is None:
        return dict(steps=steps, surface_errors=surface, g40=verdict(steps, surface))
    return dict(steps=steps, surface_errors=surface, mac_front=front,
                g40=mac_verdict(folder, steps, front, surface, failures))


def markdown(found):
    lines = ['', '## Window close order (G40)', '']
    start = found['steps'][0]['t'] if found['steps'] else 0
    lines += ['- +%.3f s %s: %s' % (s['t'] - start, s['thread'], s['event'])
              for s in found['steps']] or ['- no close-order lines']
    lines += ['- %(file)s:%(line)d front %(t).2f s: %(event)s' % s
              for s in found.get('mac_front', [])]
    lines.append('- G40 closed by this quit: %(closed)s (%(why)s)' % found['g40'])
    return lines
