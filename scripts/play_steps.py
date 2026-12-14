"""The scenario step grammar shared by every backend: expansion, shot names and the step runner."""
import json
import re
import time
from pathlib import Path

import play_control
import play_host

INPUTS = Path(__file__).resolve().parent / 'inputs'


def expand(steps):
    """Steps as (step, settle) pairs: 'press A ; 4 * 20' is 20 x ('press A', 4.0), as nxrs's;
    '(press A ; 1 | shot fight) * 3' repeats a group of steps (minutes of timed play)."""
    result = []
    for value in steps:
        group = re.fullmatch(r'\s*\((.+)\)\s*\*\s*(\d+)\s*', value)
        if group:
            result += expand(group.group(1).split('|')) * int(group.group(2))
            continue
        match = re.fullmatch(r'\s*(.*?)\s*(?:;\s*([\d.]+))?\s*(?:\*\s*(\d+))?\s*', value)
        if not match or not match.group(1):
            raise ValueError('bad step %r' % value)
        result += [(match.group(1), float(match.group(2) or 0))] * int(match.group(3) or 1)
    return result


def shot_file(name):
    if name.startswith('window '):
        name = name[7:]
    return re.sub(r'[^A-Za-z0-9]+', '_', name).strip('_')[:40]


class Run:
    group_clock = None
    clean_enabled = False
    clean_probe = None

    def enable_group_clock(self, name=None, env=None):
        import play_group_clock
        self.group_clock = play_group_clock.Clock()
        self.clean_enabled = (name == 'fl60-restore-probe' and env is not None
                              and env.get('PSXRS_DIAG_GROUP_CLOCK') == '1'
                              and env.get('PSXRS_LIFT_PROGRESS') in ('1', '2')
                              and env.get('PSXRS_DIAG_PLAIN_PROGRESS') != '1'
                              and env.get('PSXRS_DIAG_PAD_READS') == '1'
                              and env.get('PSXRS_GPU_BUS') == '02')

    def __init__(self, folder, process, steps, seconds, sock_dir=None):
        self.folder, self.process, self.steps, self.limit = folder, process, steps, seconds
        self.sock_dir = sock_dir
        self.started = time.monotonic()
        self.steps_done = 0
        self.current_step = None
        self.shots = 0
        self.quit_sent = False
        self.pending = set()
        self.deadline = None
        self.cleaning = False
        self.events = (folder / 'steps.jsonl').open('a', encoding='utf-8')

    def note(self, **values):
        values['t'] = round(time.monotonic() - self.started, 2)
        self.events.write(json.dumps(values) + '\n')
        self.events.flush()

    def control(self, line, timeout=10):
        word, _, rest = line.partition(' ')
        inputs = rest.split('~', 1)[0]
        if word == 'press' and not self.clean_probe:
            self.pending.add(inputs)  # Missing reply may still mean the press was applied.
        if self.deadline and not self.cleaning and word not in ('release', 'quit'):
            timeout = min(timeout, self.deadline.remaining())
            if timeout <= 0:
                raise TimeoutError('overall run deadline')
        timing = {}
        if self.group_clock:
            timing['qpc_request'] = self.group_clock.sample()
        if self.clean_probe:
            self.clean_probe.request(line, timing.get('qpc_request'))
            if word == 'press':
                self.pending.add(inputs)
        try:
            reply = play_control.pipe(self.process.pid, line, timeout, self.sock_dir).strip()
            if self.group_clock:
                timing['qpc_reply'] = self.group_clock.sample()
            if self.clean_probe:
                self.clean_probe.response = reply, timing.get('qpc_reply'), self.now()
            self.note(ctl=line, reply=reply, **timing)
            if word == 'release' and reply.startswith('released '):
                self.pending.discard(inputs)
            return reply
        except (OSError, TimeoutError) as error:
            if self.group_clock:
                timing['qpc_error'] = self.group_clock.sample()
            self.note(ctl=line, error=str(error), **timing)
            return None

    def release_inputs(self):
        self.cleaning = True
        if self.process.poll() is not None:
            self.pending.clear()  # Exited host owns no live inputs; never contact a reused PID.
            return []
        failures = []
        until = time.monotonic() + 2
        for inputs in sorted(self.pending):
            if time.monotonic() >= until:
                failures.append('release cleanup deadline; remaining input cleared by player exit')
                break
            reply = self.control('release ' + inputs, 0.25)
            if not reply or not reply.startswith('released '):
                failures.append(inputs)
        return failures

    def shot(self, name):
        self.shots += 1
        path = self.folder / ('%02d-%s.png' % (self.shots, shot_file(name)))
        reply = self.control('capture %s' % path, 20)
        if not reply or reply.startswith('error') or not path.is_file():
            raise ValueError('required capture failed: %s: %r' % (path, reply))

    def step(self, word, rest, step):
        """One step other than wait and shot. A backend's run adds its own words here."""
        if word == 'replay':
            raise ValueError('replay is unavailable for this backend')
        if word == 'quit':
            if failures := self.release_inputs():
                raise ValueError('release before quit failed: %s' % failures)
        reply = self.control(step)
        prefix = {'press': 'pressed ', 'release': 'released ', 'touch': 'touch down ',
                  'key': 'key ', 'unkey': 'key ', 'motion': 'motion '}.get(word)
        if prefix and (not reply or not reply.startswith(prefix)):
            raise ValueError('required %s reply missing/rejected: %r' % (word, reply))
        expected = (reply and 'unavailable: runtime is not active in shell backend' in reply
                    and word in ('gfx', 'threads', 'gaps', 'counters'))
        if not expected and (not reply or reply.startswith('error')):
            raise ValueError('required command failed: %s: %r' % (step, reply))
        if word == 'quit':
            self.quit_sent = True

    def settle(self, seconds):
        remaining = max(0, self.limit - (time.monotonic() - self.started))
        time.sleep(min(seconds, remaining))
        if seconds > remaining:
            raise TimeoutError('deadline before required wait completed')

    def execute(self):
        self.note(started=str(self.process.args[0]), pid=self.process.pid)
        status = self.control('status')
        if status is None:
            return 'pipe unavailable'
        for index, (step, settle) in enumerate(self.steps):
            if self.process.poll() is not None or time.monotonic() - self.started > self.limit:
                return 'player ended or deadline before required steps completed'
            word, _, rest = step.partition(' ')
            self.current_step = word
            self.note(step=index + 1, of=len(self.steps), action=step)
            if word == 'wait':
                settle += float(rest)
            elif word == 'shot':
                self.shot(rest)
            else:
                self.step(word, rest, step)
            if settle:
                self.settle(settle)
            self.steps_done = index + 1
        return None
