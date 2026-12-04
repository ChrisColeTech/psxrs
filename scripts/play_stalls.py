"""Frames over 100 ms grouped by their dominant phase (lead, 2026-12-04): what a long frame
spent its time on, from the per-frame rows. Phases are the frame rows' `*_ms` columns beyond
the base five (lane 1's per-frame submit phases, when the host writes them), plus `present`
(the flip), `capture` (a harness capture overlapped the frame) and `outside submit` (the rest:
guest code, HLE, transport). Count columns (any extra column not ending in `_ms`, e.g. shader
translations and pipeline creations) are summed per group. Without phase columns a frame's
submit is one phase, `submit`. Only reads.
"""
import statistics

from play_frames import STALL_MS, captures, read, select, shift


def phases(row):
    """The frame's time by phase, in ms."""
    extra = {name[:-3]: value for name, value in row['extra'].items() if name.endswith('_ms')}
    found = dict(extra) if extra else dict(submit=row['submit'])
    found['present'] = row['flip']
    found['outside submit'] = max(0.0, row['interval'] - row['submit'] - row['flip'])
    return found


def overlaps(row, offset, taken, margin=0.05):
    """Whether a harness capture (request to reply) overlapped the frame."""
    end = row['end'] + offset
    begin = end - row['interval'] / 1000
    return any(asked - margin <= end and begin <= replied + margin for asked, replied in taken)


def counts(row):
    return {name: value for name, value in row['extra'].items() if not name.endswith('_ms')}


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
        named = ', '.join('%s %g' % item for item in sorted(entry['counts'].items()))
        lines.append('| %(phase)s | %(frames)d | %(seconds)s | %(median_ms)s | %(max_ms)s | '
                     % entry + (named or '-') + ' |')
    return lines
