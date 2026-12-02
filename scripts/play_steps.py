"""The scenario step grammar shared by every backend: expansion, shot names and the step runner."""
import json
import re
import time
from pathlib import Path

import play_control

INPUTS = Path(__file__).resolve().parent / 'inputs'


def expand(steps):
    result = []
    for value in steps:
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
    def __init__(self, folder, process, steps, seconds):
        self.folder, self.process, self.steps, self.limit = folder, process, steps, seconds
        self.started = time.monotonic()
        self.steps_done = 0
        self.shots = 0
        self.quit_sent = False
        self.events = (folder / 'steps.jsonl').open('a', encoding='utf-8')

    def note(self, **values):
        values['t'] = round(time.monotonic() - self.started, 2)
        self.events.write(json.dumps(values) + '\n')
        self.events.flush()

    def control(self, line, timeout=10):
        try:
            reply = play_control.pipe(self.process.pid, line, timeout).strip()
            self.note(ctl=line, reply=reply)
            return reply
        except (OSError, TimeoutError) as error:
            self.note(ctl=line, error=str(error))
            return None

    def shot(self, name):
        self.shots += 1
        path = self.folder / ('%02d-%s.png' % (self.shots, shot_file(name)))
        self.control('capture %s' % path, 20)
        if not path.is_file():
            self.note(shot=path.name, error='capture did not produce a PNG')

    def step(self, word, rest, step):
        """One step other than wait and shot. A backend's run adds its own words here."""
        if word == 'replay':
            source = INPUTS / rest
            self.note(ctl=step, error='runtime is not active in shell backend' if source.exists()
                      else 'input replay file does not exist')
            return
        self.control(step)
        if word == 'quit':
            self.quit_sent = True

    def settle(self, seconds):
        time.sleep(seconds)

    def execute(self):
        self.note(started=str(self.process.args[0]), pid=self.process.pid)
        status = self.control('status')
        if status is None:
            return 'pipe unavailable'
        for index, (step, settle) in enumerate(self.steps):
            if self.process.poll() is not None or time.monotonic() - self.started > self.limit:
                break
            word, _, rest = step.partition(' ')
            self.note(step=index + 1, of=len(self.steps), action=step)
            if word == 'wait':
                settle += float(rest)
            elif word == 'shot':
                self.shot(rest)
            else:
                self.step(word, rest, step)
            self.steps_done = index + 1
            if settle:
                self.settle(settle)
        return None
