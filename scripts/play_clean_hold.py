"""One capture-free operator press inside the existing supervised Windows lift watch."""
import re
import time

import play_supervise
from play_group_clock import NS
from play_hold_evidence import Evidence, NEUTRAL, require
from play_watch import End, Stop

COMMANDS = {'clean-hold LUp~28': 'left stick y 0',
            'clean-hold Circle+LUp~28': 'Circle+left stick y 0'}


def authorize(run, lines):
    require(run.clean_enabled and run.current_step == 'watch' and run.group_clock
            and play_supervise.enabled() and type(run.guard) is play_supervise.Guard,
            'requires supervised restore watch, bus 02, pad reads and group clock')
    require(not getattr(run, 'clean_used', False) and not run.clean_probe, 'already used')
    require(len(lines) == run.sent + 1 and lines[-1] in COMMANDS, 'invalid or mixed commands')
    history = getattr(run, 'operator_acks', [])
    require([line for line, _ in history] == lines[:-1], 'unconfirmed command history')
    # `pending` is a cleanup set, not the queue. Even expired timed inputs stay there.
    cleanup = set()
    for line, ack in history:
        match = re.fullmatch(r'press (\S+?)~(\d+(?:\.\d+)?)', line)
        require(match and '~' not in match[1] and 0 < float(match[2]) <= 30
                and ack + float(match[2]) < run.now(), 'previous press may still be active')
        cleanup.add(match[1])
    require(run.pending == cleanup, 'unaccounted input')


class Hold:
    def __init__(self, run, lines):
        self.run, self.lines = run, lines
        self.guard, self.clock = run.guard, run.group_clock
        self.cleanup = run.pending.copy()
        self.inputs = lines[-1].split()[1]
        self.press = 'press ' + self.inputs
        self.evidence = Evidence(run, self.inputs)
        self.until = min(870, run.limit)
        self.previous = None

    def gate(self):
        run, guard = self.run, self.guard
        guard.ensure()
        require(run.pending == self.cleanup and run.sent == len(self.lines)
                and run.commands.read_text(encoding='utf-8').splitlines() == self.lines,
                'operator queue changed')
        require(run.guard is guard and guard.owner is run and guard.is_alive()
                and not guard.done.is_set() and run.now() < guard.until, 'inactive guard')
        require(run.watcher and run.watcher.is_alive() and not run.watcher.found
                and run.watcher.player == run.process.pid and run.process.poll() is None,
                'player or ownership interrupted')
        require(not run.cleaning and not run.quit_sent and not run.mute
                and run.current_step == 'watch' and run.group_clock is self.clock,
                'interrupted watch')
        require(run.deadline and run.deadline.process is run.process
                and run.deadline.timer_fired is None and not run.deadline.forced
                and run.deadline.remaining() > 6 and run.now() + 6 < self.until,
                'no post-shot or end margin')
        guard.ensure()

    def room(self, extra=0):
        now = self.run.now()
        require(now + extra + 4 < 830 and now + extra + 40 < self.until
                and self.run.deadline.remaining() > extra + 40, 'no dispatch or end margin')

    def request(self, line, sample):
        """Run.control callback after sampling, before the actual pipe operation."""
        require(self.start is None and (line == self.expected or
                (self.expected == 'capture' and line.startswith('capture '))),
                'unexpected control')
        self.gate()
        self.start = self.evidence.stamp(sample, self.run.now()) - self.evidence.pad
        if self.previous is not None:
            require(self.start - self.previous < NS, 'stale status or interrupted polling')
        if line == self.press:
            self.room()
            self.cleanup.add(self.inputs.split('~')[0])
        self.guard.ensure()

    def exchange(self, expected, operation):
        self.gate()
        self.expected, self.start, self.response = expected, None, None
        operation()
        self.gate()
        require(self.start is not None and self.response, 'missing exchange')
        reply, sample, observed = self.response
        end = self.evidence.stamp(sample, observed) + self.evidence.pad
        require(0 <= self.run.now() - observed < 0.9, 'stale result')
        require(reply and not reply.startswith('error'), 'failed exchange')
        if expected != 'capture':
            require(end - self.start < NS, 'stale exchange')
        self.previous = None if expected == 'capture' else self.start
        return reply, (self.start, end)

    def status(self):
        reply, bounds = self.exchange('status', self.run.check)
        count, effective = self.evidence.status(reply, bounds)
        return count, effective, bounds

    def advancing(self, previous=None):
        if previous is None:
            previous, effective, _ = self.status()
            require(effective == NEUTRAL, 'not neutral')
        time.sleep(0.25)
        count, effective, _ = self.status()
        require(effective == NEUTRAL and count > previous, 'no fresh neutral progress')

    def perform(self):
        run = self.run
        self.room(8)
        self.advancing()
        self.room(7)
        self.exchange('capture', lambda: run.capture('clean-before'))
        self.advancing()
        reply, press = self.exchange(self.press, lambda: run.control(self.press))
        require(reply == 'pressed ' + COMMANDS[self.lines[-1]], 'unexpected press reply')
        run.note(clean_hold='pressed', inputs=self.inputs, qpc_ns=press)
        while True:
            count, effective, bounds = self.status()
            if self.evidence.observe(effective, bounds, press):
                break
            time.sleep(0.25)
        self.advancing(count)
        self.exchange('capture', lambda: run.capture('clean-after'))
        run.note(clean_hold='complete', inputs=self.inputs)


def execute(run, lines):
    authorize(run, lines)
    run.clean_used = True
    run.sent += 1
    run.clean_probe = Hold(run, lines)
    try:
        run.clean_probe.perform()
    except End as error:
        raise Stop('clean hold interrupted by end') from error
    finally:
        run.clean_probe = None
