"""The window's close order (G40, lane 1): `close-order <unix s.ms> <thread>: <event>` lines on
the player's stderr. Lifecycle information, not faults; the report shows them and whether
this quit closed G40's way: the presentation detached before DestroyWindow, nothing failed
on the way, and no surface error appears anywhere in the run's output.
"""
import re
from pathlib import Path

import play_progress

LINE = re.compile(r'close-order (\d+\.\d+) ([^:]+): (.*)')
DETACHED = 'presentation detached: swapchain retired'
DESTROYED = 'DestroyWindow returned'
FAILED = ('detach failed', 'present failed', 'close failed', 'destroyed false')
SURFACE = re.compile(r'surface.*failed|SURFACE_LOST|VkResult -1000000000', re.I)


def read(path):
    """The close-order steps in order, and the run's non-close-order surface error lines."""
    steps, surface = [], []
    path = Path(path)
    if not path.is_file():
        return steps, surface
    with path.open(encoding='utf-8', errors='replace') as stream:
        for number, line in enumerate(stream, 1):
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


def summary(folder):
    steps, surface = read(Path(folder) / 'player.out.txt')
    return dict(steps=steps, surface_errors=surface, g40=verdict(steps, surface))


def markdown(found):
    lines = ['', '## Window close order (G40)', '']
    start = found['steps'][0]['t'] if found['steps'] else 0
    lines += ['- +%.3f s %s: %s' % (s['t'] - start, s['thread'], s['event'])
              for s in found['steps']] or ['- no close-order lines']
    lines.append('- G40 closed by this quit: %(closed)s (%(why)s)' % found['g40'])
    return lines
