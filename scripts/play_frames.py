"""Per-frame rows of a run (`PSXRS_LIFT_FRAMES`, `frames.csv`) over a window in harness seconds:
guest flips, FPS, median/p95/p99 intervals, the share over 33.34 ms, stalls over 100 ms, the
slowest rolling 60 s, submit and flip time per frame (docs/09 §7.4). Accepted presents (frames
shown in the window) come from the front's 1-s metrics rows, CPU load from the driver's notes.
Only reads.

    py scripts/play.py frames <run folder> <from s> <to s>
"""
import csv
import json
import math
from pathlib import Path

LONG_MS, STALL_MS = 33.34, 100.0
ROLLING_SECONDS, ROLLING_FPS = 60.0, 59.5
GATE = dict(median=16.67, p95=17.5, p99=20.0, long_share=0.1)
CAPTURE_MARGIN = 1.0  # seconds around a capture whose frames the clean fps leaves out


BASE = ('end_ms', 'interval_ms', 'flip_ms', 'submits', 'submit_ms')


def read(path):
    """(start_unix_ms or None, rows); a row: end s, interval ms or None, flip ms, submits, ms,
    and `extra`: any further columns the header names (lane 1's per-frame submit phases and
    compile counts), by name, as numbers. Columns follow the `#end_ms,...` header line."""
    start, rows, names = None, [], list(BASE)
    for line in Path(path).read_text(encoding='utf-8').splitlines():
        if line.startswith('#start_unix_ms='):
            start = int(line.split('=', 1)[1])
        elif line.startswith('#end_ms'):
            names = line[1:].split(',')
        elif line and not line.startswith('#'):
            value = dict(zip(names, line.split(',')))
            interval = value['interval_ms']
            rows.append(dict(end=float(value['end_ms']) / 1000,
                             interval=float(interval) if interval else None,
                             flip=float(value['flip_ms']), submits=int(value['submits']),
                             submit=float(value['submit_ms']),
                             extra={name: float(value[name] or 0) for name in names
                                    if name not in BASE}))
    return start, rows


def shift(folder, start_ms):
    """Harness seconds at the rows' time 0, from the host's start and the harness's spawn."""
    result = json.loads((Path(folder) / 'result.json').read_text(encoding='utf-8'))
    spawned = result.get('spawned_unix')
    if start_ms is None or spawned is None:
        raise ValueError('frames cannot be aligned: start_unix_ms or spawned_unix missing')
    return start_ms / 1000 - spawned


def rank(values, percent):
    """Nearest rank, as the host's progress line computes it."""
    ordered = sorted(values)
    return ordered[max(1, math.ceil(len(ordered) * percent / 100)) - 1]


def rolling(ends, seconds=ROLLING_SECONDS):
    """The fewest flips per second over any `seconds` window starting at a flip and ending
    inside the selection; None when the selection is shorter than one window."""
    if not ends or ends[-1] - ends[0] < seconds:
        return None
    least, later = None, 0
    for index, first in enumerate(ends):
        if first + seconds > ends[-1]:
            break
        later = max(later, index)
        while later + 1 < len(ends) and ends[later + 1] <= first + seconds:
            later += 1
        rate = (later - index) / seconds
        least = rate if least is None else min(least, rate)
    return least


def select(rows, low, high, offset):
    """Rows whose whole interval lies inside [low, high] harness seconds."""
    return [row for row in rows if row['interval'] is not None
            and low <= row['end'] + offset - row['interval'] / 1000
            and row['end'] + offset <= high]


def stats(rows):
    if not rows:
        return dict(frames=0, fps=None)
    intervals = [row['interval'] for row in rows]
    spent = sum(intervals) / 1000
    long = sum(value > LONG_MS for value in intervals)
    stalls = [round(value, 1) for value in intervals if value > STALL_MS]
    least = rolling([row['end'] for row in rows])
    found = dict(frames=len(rows), seconds=round(spent, 3), fps=round(len(rows) / spent, 3),
                 median=rank(intervals, 50), p95=rank(intervals, 95), p99=rank(intervals, 99),
                 most=max(intervals), long_share=round(100 * long / len(rows), 3),
                 stalls=len(stalls), stall_ms=stalls[:10], rolling_60s_min_fps=least,
                 submits_per_frame=round(sum(row['submits'] for row in rows) / len(rows), 2),
                 submit_ms_per_frame=round(sum(row['submit'] for row in rows) / len(rows), 3),
                 flip_ms_per_frame=round(sum(row['flip'] for row in rows) / len(rows), 3),
                 flip_ms_p95=rank([row['flip'] for row in rows], 95))
    found['gate'] = dict(
        median=found['median'] <= GATE['median'], p95=found['p95'] <= GATE['p95'],
        p99=found['p99'] <= GATE['p99'], long_share=found['long_share'] <= GATE['long_share'],
        stalls=not stalls, rolling_60s=least is not None and least >= ROLLING_FPS)
    return found


def presents(folder, low, high):
    """Frames the window showed (accepted presents) from the front's metrics rows, and the
    host process's CPU share; None when no metrics file is found."""
    found = sorted(Path(folder).rglob('metrics-*.csv'))
    if not found:
        return None
    rows = []
    with found[-1].open(encoding='utf-8') as stream:
        for row in csv.reader(line for line in stream if not line.startswith('#')):
            if row and low <= float(row[0]) <= high:
                rows.append((float(row[0]), int(row[1]), float(row[3])))
    if len(rows) < 2:
        return None
    seconds, shown = rows[-1][0] - rows[0][0], rows[-1][1] - rows[0][1]
    return dict(file=found[-1].name, shown=shown, seconds=round(seconds, 1),
                fps=round(shown / seconds, 3) if seconds else None,
                process_cpu_percent=round(sum(row[2] for row in rows) / len(rows), 1))


def loads(folder, low, high):
    steps = Path(folder) / 'steps.jsonl'
    if not steps.is_file():
        return []
    values = [json.loads(line) for line in steps.read_text(encoding='utf-8').splitlines()]
    return [entry['load'] for entry in values if 'load' in entry and low <= entry['t'] <= high]


def captures(folder):
    """(requested, replied) harness seconds of every capture, from steps.jsonl."""
    steps = Path(folder) / 'steps.jsonl'
    if not steps.is_file():
        return []
    rows = [json.loads(line) for line in steps.read_text(encoding='utf-8').splitlines()]
    return [(row['requested_at'], row.get('reply_at', row['requested_at'])) for row in rows
            if 'capture' in row and 'requested_at' in row]


def away(rows, offset, taken, margin=CAPTURE_MARGIN):
    """The rows whose frame ended more than `margin` s from every capture's request and reply
    (lead: a capture can stall the guest; the fps readout must not count it)."""
    return [row for row in rows
            if all(abs(row['end'] + offset - at) > margin for pair in taken for at in pair)]


def measure(folder, intervals):
    """Statistics over the rows inside any of `intervals` ([low, high] harness seconds). The
    rolling 60 s is the slowest within one interval: a gap between intervals is not a frame."""
    folder = Path(folder)
    start, rows = read(folder / 'frames.csv')
    offset = shift(folder, start)
    parts = [select(rows, low, high, offset) for low, high in intervals]
    found = stats([row for part in parts for row in part])
    clear = stats(away([row for part in parts for row in part], offset, captures(folder)))
    found['away_from_captures'] = {key: clear.get(key) for key in
                                   ('frames', 'seconds', 'fps', 'median', 'p95')}
    if len(parts) > 1 and found['frames']:
        each = [rolling([row['end'] for row in part]) for part in parts]
        each = [value for value in each if value is not None]
        found['rolling_60s_min_fps'] = min(each) if each else None
        found['gate']['rolling_60s'] = bool(each) and min(each) >= ROLLING_FPS
    load = [value for low, high in intervals for value in loads(folder, low, high)]
    shown = [presents(folder, low, high) for low, high in intervals]
    shown = [part for part in shown if part]
    found.update(window=intervals, offset_s=round(offset, 3), presents=dict(
        shown=sum(part['shown'] for part in shown),
        seconds=round(sum(part['seconds'] for part in shown), 1),
        process_cpu_percent=max(part['process_cpu_percent'] for part in shown),
        file=shown[0]['file']) if shown else None,
        machine_load=dict(mean=round(sum(load) / len(load), 1), low=min(load),
                          high=max(load)) if load else None)
    if found['presents'] and found['presents']['seconds']:
        found['presents']['fps'] = round(found['presents']['shown'] /
                                         found['presents']['seconds'], 3)
    return found


def summary(folder, low, high):
    return json.dumps(measure(folder, [[low, high]]), indent=1)
