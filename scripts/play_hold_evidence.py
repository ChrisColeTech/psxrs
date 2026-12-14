"""Host evidence only. Status is a snapshot somewhere inside its control exchange."""
from play_group_clock import NS, checked
from play_watch import Stop


def require(ok, reason):
    if not ok:
        raise Stop('clean hold: ' + reason)


def snapshot(button, y):
    return ('Snapshot { buttons: {%s}, axes: Axes { left: (128, %d), right: (128, 128), '
            'l2: 0, r2: 0 } }' % (button, y))


NEUTRAL = snapshot('', 128)


class Evidence:
    def __init__(self, run, inputs):
        self.run = run
        self.hz = getattr(run.group_clock, 'hz', 0)
        require(type(self.hz) is int and self.hz > 0, 'missing QPC frequency')
        self.pad = -(-NS // self.hz) + 1
        self.last_tick = self.origin = None
        self.active = snapshot('Circle' if inputs.startswith('Circle+') else '', 0)
        self.last_active = None
        self.count = 0

    def stamp(self, sample, now):
        try:
            ns = checked(sample, self.hz)
        except ValueError as error:
            raise Stop('clean hold: invalid QPC: %s' % error) from error
        require(ns > 0 and (self.last_tick is None or sample['ticks_before'] >= self.last_tick),
                'invalid or reversed QPC')
        self.last_tick = sample['ticks_after']
        if self.origin is None:
            self.origin = ns, now
        start, then = self.origin
        # Coarse elapsed time is a discontinuity check, never the QPC join.
        require(abs((ns - start) / NS - (now - then)) < 0.1, 'clock disagreement or stale sample')
        return ns

    def status(self, reply, bounds):
        fields = {}
        for line in reply.splitlines():
            key, _, value = line.partition(' ')
            if key in ('frame', 'lifecycle', 'accepted_presents', 'effective_input'):
                require(key not in fields, 'duplicate status field')
                fields[key] = value
        count = fields.get('accepted_presents', '')
        require(fields.get('lifecycle') == 'running' and fields.get('frame', '').isdecimal()
                and int(fields['frame']) > 0 and count.isdecimal()
                and int(count) == self.run.guard.present and int(count) > 0,
                'not a running presentation')
        effective = fields.get('effective_input')
        require(effective in (NEUTRAL, self.active), 'unexpected effective input')
        self.run.note(clean_hold='status', qpc_ns=bounds, accepted_presents=int(count),
                      effective_input=effective)
        return int(count), effective

    def observe(self, effective, bounds, press):
        """Require an observed active interval, not just an ack and a later neutral."""
        start, end = bounds
        require(end <= press[1] + 29 * NS, 'no timely neutral return')
        if effective == self.active:
            self.count += 1
            self.last_active = start
            return False
        require(self.last_active is not None, 'missing active observation')
        require(end >= press[0] + 28 * NS, 'early neutral')
        require(end - self.last_active <= NS, 'ambiguous release')
        require(self.last_active >= press[1] + 27 * NS, 'short observed hold')
        self.run.note(clean_hold='neutral', press_qpc_ns=press, active_samples=self.count,
                      release_qpc_ns=(self.last_active, end), qpc_hz=self.hz)
        return True
