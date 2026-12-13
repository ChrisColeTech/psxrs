"""Read complete progress groups within a verified leg, in harness seconds.

    py scripts/play_buckets.py RUN START END

Draw-path wall stamps are adjacent to the counter swaps, not exact job boundaries.
Counts and service times are per flip. Workers overlap; never sum these columns.
"""
import argparse
import json
from pathlib import Path
import re

import play_progress

WALL = re.compile(r'draw path inclusive wall unix_ms (\d+):')
DRAIN = re.compile(r'\d+ a dispatch \(\d+ draws, ([\d.]+) ms\)')


def row(window, end, drain):
    _, _, flips, _, elapsed, _ = window.graphics
    if not flips or not elapsed or window.rows != 1 or end is None:
        return None
    if 'submits' not in window.times or 'dispatches' not in window.timers:
        return None
    phases = window.renderer
    if not all(k in phases for k in ('draws', 'reads', 'looks', 'binds', 'programs')):
        return None
    count, spent = window.timers['dispatches']
    result = dict(start=end - elapsed / 1000, end=end, flips=flips,
                  draws=phases['draws'][0] / flips, dispatches=count / flips,
                  command_ms=window.times['submits'][0] / flips, dispatch_ms=spent / flips,
                  dispatch_drain_ms=drain / flips if drain is not None else None)
    for phase, key in [('looks', 'looks'), ('reads', 'reads'), ('binds', 'binds'),
                       ('programs', 'programs'), ('bind-waits', 'bind_wait'),
                       ('batch-waits', 'batch_wait')]:
        result[key + '_ms'] = phases[phase][1] / flips if phase in phases else None
    return result


def buckets(lines, spawned, low, high):
    """No extrapolation of partial rows and no fallback to unrelated import stamps."""
    window = end = drain = None
    for line in lines:
        if 'graphics: ' in line:
            if window:
                item = row(window, end, drain)
                if item and low <= item['start'] and item['end'] <= high:
                    yield item
            window, end, drain = play_progress.Window(), None, None
        if not window:
            continue
        window.read(line, 0)
        if stamp := WALL.search(line):
            end = int(stamp[1]) / 1000 - spawned
        if match := DRAIN.search(line):
            drain = float(match[1])
    if window:
        item = row(window, end, drain)
        if item and low <= item['start'] and item['end'] <= high:
            yield item


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path)
    parser.add_argument('start', type=float)
    parser.add_argument('end', type=float)
    args = parser.parse_args()
    result = json.loads((args.run / 'result.json').read_text(encoding='utf-8'))
    with (args.run / play_progress.OUTPUT).open(encoding='utf-8', errors='replace') as stream:
        for group in buckets(stream, result['spawned_unix'], args.start, args.end):
            print(json.dumps({k: round(v, 4) if isinstance(v, float) else v
                              for k, v in group.items()}))
