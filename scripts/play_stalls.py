"""Frames over 100 ms grouped by their dominant phase (lead, 2026-12-04): what a long frame
spent its time on, from the per-frame rows. Phases are the frame rows' `*_ms` columns beyond
the base five (lane 1's per-frame submit phases, when the host writes them), plus `present`
(the flip), `capture` (a harness capture overlapped the frame) and `outside submit` (the rest:
guest code, HLE, transport; the interval less the flip and the larger of the submit and the
renderer's phases, which since F1 run on the command thread after a submit that only queues). Count columns (any extra column not ending in `_ms`, e.g. shader
translations and pipeline creations) are summed per group, and so are the read kinds
(`read_<kind>_ms`, `read_<kind>_bytes`): they split the reads, so they are never phases of their
own. Without phase columns a frame's submit is one phase, `submit`. Only reads.
"""
import statistics

from play_frames import STALL_MS, captures, read, select, shift

# The frame rows' read-kind columns' prefix (`constants/frames.rs`).
READ_KIND = 'read_'


def phases(row):
    """The frame's time by phase, in ms."""
    extra = {name[:-3]: value for name, value in row['extra'].items()
             if name.endswith('_ms') and not name.startswith(READ_KIND)}
    found = dict(extra) if extra else dict(submit=row['submit'])
    found['present'] = row['flip']
    # Since F1 a submit only queues its work, which the command thread does beside the guest:
    # the renderer's phases, not the submit's own time, are what the frame waited on then.
    renderer = max(row['submit'], sum(extra.values()))
    found['outside submit'] = max(0.0, row['interval'] - renderer - row['flip'])
    return found


def overlaps(row, offset, taken, margin=0.05):
    """Whether a harness capture (request to reply) overlapped the frame."""
    end = row['end'] + offset
    begin = end - row['interval'] / 1000
    return any(asked - margin <= end and begin <= replied + margin for asked, replied in taken)


def counts(row):
    """The row's counts and its read kinds' ms and bytes."""
    return {name: value for name, value in row['extra'].items()
            if not name.endswith('_ms') or name.startswith(READ_KIND)}


def shown(name, value):
    """A summed count as the table shows it: bytes in MB, ms to a tenth."""
    if name.endswith('_bytes'):
        return '%s %.1f MB' % (name[:-6], value / 1e6)
    return '%s %s' % (name, round(value, 1) if name.endswith('_ms') else '%g' % value)


def table(folder, intervals, longest=STALL_MS):
    """One entry per dominant phase: frames, seconds, median and max ms, summed counts."""
    start, rows = read(folder / 'frames.csv')
    offset = shift(folder, start)
    chosen = [row for low, high in intervals for row in select(rows, low, high, offset)]
    long = [row for row in chosen if row['interval'] > longest]
    taken = captures(folder)
    groups = {}
    for row in long:
        spent = phases(row)
        group = 'capture' if overlaps(row, offset, taken) else max(spent, key=spent.get)
        entry = groups.setdefault(group, dict(phase=group, intervals=[], counts={}))
        entry['intervals'].append(row['interval'])
        for name, value in counts(row).items():
            entry['counts'][name] = entry['counts'].get(name, 0) + value
    found = []
    for entry in sorted(groups.values(), key=lambda entry: -len(entry['intervals'])):
        values = entry.pop('intervals')
        found.append(dict(entry, frames=len(values), seconds=round(sum(values) / 1000, 2),
                          median_ms=round(statistics.median(values), 1),
                          max_ms=round(max(values), 1)))
    return found


def markdown(found):
    lines = ['', '## Frames over %d ms by dominant phase' % STALL_MS, '']
    if not found:
        return lines + ['- none']
    lines += ['| phase | frames | seconds | median ms | max ms | counts |',
              '|---|---|---|---|---|---|']
    for entry in found:
        named = ', '.join(shown(*item) for item in sorted(entry['counts'].items()))
        lines.append('| %(phase)s | %(frames)d | %(seconds)s | %(median_ms)s | %(max_ms)s | '
                     % entry + (named or '-') + ' |')
    return lines
