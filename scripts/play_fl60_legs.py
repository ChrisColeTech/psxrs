"""Offline Windows lift movement windows. Verify the views and releases before comparing.

    py scripts/play_fl60_legs.py RUN

Seconds from the acknowledged action, not nominal scenario time. Each long action has
two separate windows. Front samples count accepted presents; intervals are guest flips.
"""
import json
from pathlib import Path
import statistics
import sys

import play_frames as frames


def windows(events, captures):
    number = 0
    for event in events:
        command = event.get('ctl', '')
        if not number and command != 'press LUp~12':
            continue
        if not command.startswith(('press ', 'key ')):
            continue
        prefix = 'key ' if command.startswith('key ') else 'pressed '
        if not event.get('reply', '').startswith(prefix):
            raise ValueError('missing acknowledgement: ' + command)
        length = float(command.split('~')[1])
        number += 1
        for begin in ([2, 14] if length >= 28 else [2]):
            low, high = event['t'] + begin, event['t'] + begin + 9
            if length < begin + 10 or any(
                    a <= high + frames.CAPTURE_MARGIN and b >= low - frames.CAPTURE_MARGIN
                    for a, b in captures):
                raise ValueError('short or capture-contaminated hold: ' + command)
            yield number, command, low, high


def spans_for(scenario, events, captures):
    spans = list(windows(events, captures))
    if scenario in ('fl60-booth', 'fl60-watch'):
        if [s[1] for s in spans] != ['press LUp~12', 'press Circle+LUp~12']:
            raise ValueError('expected booth walk then first neon hold')
    elif scenario != 'fl60-speed' or len(spans) != 11:
        raise ValueError('incomplete movement sequence')
    return spans


def measure(folder):
    result = json.loads((folder / 'result.json').read_text(encoding='utf-8'))
    meta = json.loads((folder / 'run.json').read_text(encoding='utf-8'))
    if (meta.get('cache_discovery') or result.get('cache_discovery')
            or meta['backend'] != 'lift'
            or not result['success'] or result['steps_done'] != result['steps']):
        raise ValueError('requires a successful complete lift movement run')
    events = [json.loads(s) for s in (folder / 'steps.jsonl').read_text(encoding='utf-8').splitlines()]
    start, rows = frames.read(folder / 'frames.csv')
    offset = frames.shift(folder, start)
    spans = spans_for(meta['scenario'], events, frames.captures(folder))
    for number, command, low, high in spans:
        part = frames.select(rows, low, high, offset)
        shown = frames.presents(folder, low, high)
        if not part or not shown or shown['seconds'] < 6:
            raise ValueError(f'missing samples at {low}')
        stats = frames.stats(part)
        intervals = [row['interval'] for row in part]
        stats['over_budget_pct'] = round(100 * sum(t > 16.67 for t in intervals) / len(part), 2)
        stats['over_250'] = sum(t > 250 for t in intervals)
        means = {k: round(statistics.mean(r['extra'][k] for r in part), 3)
                 for k in part[0]['extra']}
        yield dict(leg=number, command=command, seconds=[low, high], flips=stats,
                   presents=shown, load=frames.loads(folder, low, high), per_flip=means)


if __name__ == '__main__':
    for line in measure(Path(sys.argv[1])):
        print(json.dumps(line))
