"""Shell anomaly timeline with nxrs-compatible event tuples and summaries."""
import json
import re
from pathlib import Path

STAMP = re.compile(r'^\[front\s+([\d.]+)\]\s*')
KINDS = ('control-error', 'capture-error', 'input-error', 'red')


def parse(lines):
    events, shots = [], {}
    for line in lines:
        match = STAMP.match(line)
        if not match:
            continue
        seconds = float(match.group(1))
        body = line[match.end():].strip()
        kind = None
        if body.startswith('[RED]'):
            kind = 'red'
        elif body.startswith('capture:') and ('failed' in body or 'error' in body):
            kind = 'capture-error'
        elif body.startswith('input:') and ('failed' in body or 'rejected' in body):
            kind = 'input-error'
        if body.startswith('screenshot: '):
            shots[Path(body[12:]).name] = (seconds, None)
        if kind:
            events.append((seconds, kind, 1, None, body[:400]))
    return events, shots


def from_log(path):
    path = Path(path)
    if not path.exists():
        return [], {}
    return parse(path.read_text(encoding='utf-8', errors='replace').splitlines())


def from_steps(path):
    events = []
    path = Path(path)
    if not path.exists():
        return events
    for line in path.read_text(encoding='utf-8', errors='replace').splitlines():
        entry = json.loads(line)
        # A capture cut off by the run's end has a reply of None.
        reply = entry.get('reply') or ''
        error = entry.get('error')
        if error or reply.startswith('error:'):
            text = error or reply.strip()
            # Runtime-unavailable replies are expected shell facts, not anomalies.
            if 'runtime is not active in shell backend' not in text:
                events.append((entry.get('t', 0), 'control-error', 1, None, text[:400]))
    return events


def summary(events, window):
    low, high = window or (0, 1e9)
    result = {}
    for seconds, kind, count, _, text in events:
        item = result.setdefault(kind, dict(total=0, in_window=0, first=seconds,
                                             last=seconds, example=text))
        item['total'] += count
        item['in_window'] += count if low <= seconds <= high else 0
        item['last'] = seconds
    return {kind: result[kind] for kind in KINDS if kind in result}


def near(events, seconds, before=5.0, after=.5):
    grouped = {}
    for event_time, kind, count, _, text in events:
        if seconds - before <= event_time <= seconds + after:
            item = grouped.setdefault(kind, [0, text])
            item[0] += count
    return [(kind, *grouped[kind]) for kind in KINDS if kind in grouped]
