"""Offline clock checks for intact lift group footers and their run's ctl events.

No scheduling, input inference or workload scoring. Caller verifies complete log, process
identity, same boot, workload and any independently evidenced cumulative wall corrections.
"""
from play_group_clock import NS, checked


def number(fields, key):
    value = fields.get(key)
    if isinstance(value, str) and value.isascii() and value.isdecimal():
        value = int(value)
    if type(value) is not int or value < 0:
        raise ValueError('missing or invalid ' + key)
    return value


def intersect(previous, lower, upper, name):
    if previous is not None:
        lower, upper = max(lower, previous[0]), min(upper, previous[1])
    if lower > upper:
        raise ValueError('inconsistent ' + name)
    return lower, upper


class Bridge:
    """Fields are key=value strings from successive group end lines, starting at id=1."""
    def __init__(self, groups, wall_corrections=None):
        self.offset = wall = previous_wall = None
        end = hi = last_counter = last_unix = last_after = 0
        self.windows = {}
        for index, fields in enumerate(groups, 1):
            def get(key):
                return number(fields, key)

            if (get('id') != index or get('since_ns') != end or get('flips_lo') != hi
                    or fields.get('measured') != 'true' or fields.get('trigger') not in
                    ('flip', 'submit')):
                raise ValueError('broken group sequence')
            since, end = end, get('end_ns')
            lo, hi = hi, get('flips_hi')
            if hi < lo or end - since < 10 * NS or last_after >= end:
                raise ValueError('invalid rate boundary')
            times = [get(name + '_' + edge + '_ns')
                     for name in ('phases', 'measures', 'wall', 'qpc')
                     for edge in ('before', 'after')]
            if times != sorted(times) or times[0] < end:
                raise ValueError('unordered snapshots')
            structural = index > 1 and hi > lo
            if fields.get('structural') != str(structural).lower():
                raise ValueError('structural mismatch')
            if structural:
                self.windows[index] = since, times[3]

            hz, ticks = get('qpc_hz'), get('qpc_ticks')
            if not hz or ticks <= last_counter or (index > 1 and hz != self.hz):
                raise ValueError('QPC frequency or order')
            self.hz, last_counter, last_after = hz, ticks, times[-1]
            # Outward division. Allow a tick and one ns per endpoint (cross-thread order
            # and integer conversion), twice for an Instant difference.
            self.pad = -(-NS // hz) + 1
            lower = ticks * NS // hz - last_after - 2 * self.pad
            upper = -(-ticks * NS // hz) - times[-2] + 2 * self.pad
            self.offset = intersect(self.offset, lower, upper, 'QPC origin')

            unix = get('unix_ns')
            if unix <= last_unix:
                raise ValueError('wall reversed')
            last_unix = unix
            raw = unix - times[5], unix - times[4]
            overlap = (previous_wall is not None and previous_wall[0] <= raw[1]
                       and raw[0] <= previous_wall[1])
            if (fields.get('wall_overlap') != str(overlap).lower() or
                    fields.get('adjacent') != str(structural and overlap).lower()):
                raise ValueError('wall diagnostic mismatch')
            previous_wall = raw
            # Default: no assumed slew. Only independently bounded wall movement may be
            # removed; never use the observed discrepancy itself as its explanation.
            small, large = (wall_corrections or {}).get(index, (0, 0))
            if type(small) is not int or type(large) is not int or small > large:
                raise ValueError('invalid wall correction')
            wall = intersect(wall, raw[0] - large, raw[1] - small, 'wall')
        if self.offset is None:
            raise ValueError('no group anchors')

    def control(self, event):
        """Enclose one whole exchange, not a guest edge or captured frame."""
        if (not event.get('ctl') or 'error' in event or not event.get('reply')
                or event['reply'].startswith('error')):
            raise ValueError('incomplete control')
        a, b = event.get('qpc_request'), event.get('qpc_reply')
        start, stop = checked(a, self.hz), checked(b, self.hz)
        if start > stop or a['ticks_after'] > b['ticks_before']:
            raise ValueError('reversed control')
        return start - self.pad, stop + self.pad

    def interior(self, index, lower, upper):
        """Pass conservative QPC ns edges *after* all hold and exclusion margins."""
        if index not in self.windows:
            return False
        start, stop = self.windows[index]
        return lower < start + self.offset[0] and stop + self.offset[1] < upper
