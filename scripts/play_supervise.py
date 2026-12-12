"""Opt-in Windows lift fail-stop. The timer also runs during pipe calls and captures."""
import os
import re
import threading

import play_control
from play_watch import Stop

WINDOWS = os.name == 'nt'
FLAG = 'PSXRS_FL60_SUPERVISE'
STALL = 4.0  # Beyond the 2 s status deadline and the observed 2.58 s cold splash.
FATAL = re.compile(rb'VK_ERROR_|VkResult -|device (?:lost|removed|reset)|driver reset|'
                   rb'host exception|panicked|lift guest stopped|lift import failed|'
                   rb'lift fault|fatal error|surface.*?failed|trap:|thread \d+ halted', re.I)


def enabled():
    return WINDOWS and os.environ.get(FLAG) == '1'


class Guard(threading.Thread):
    def __init__(self, run):
        super().__init__(daemon=True)
        self.owner = run
        self.until, self.present = run.now() + STALL, 0
        self.reason, self.asked = None, False
        self.lock, self.done = threading.Lock(), threading.Event()

    def trip(self, why):
        with self.lock:
            if self.reason:
                return
            self.reason = why
        process = self.owner.process
        if process.poll() is not None:
            return
        try:
            reply = play_control.pipe(process.pid, 'quit', 2.0).strip()
            self.asked = reply == 'quitting'
        except (OSError, TimeoutError) as error:
            reply = str(error)
        self.owner.say('safety stop: %s; quit: %s' % (why, reply))

    def status(self, reply, now):
        fields = dict(s.split(' ', 1) for s in (reply or '').splitlines() if ' ' in s)
        self.status_fields(fields, now)

    def status_fields(self, fields, now):
        frame = fields.get('frame', '')
        count = fields.get('accepted_presents', '0' if frame == '0' else '')
        if not frame.isdecimal() or not count.isdecimal():
            self.trip('missing or invalid status')
        elif fields.get('runtime_thread_running') == 'false' or fields.get('lifecycle') == 'stopped':
            self.trip('runtime stopped')
        elif now >= self.until or int(count) < self.present:
            self.trip('presentation progress lost')
        elif int(count) > self.present:
            self.present, self.until = int(count), now + STALL

    def check(self, now):
        if now >= self.until:
            self.trip('no presentation progress for %g s' % STALL)
        if not self.reason:
            with (self.owner.folder / 'player.out.txt').open('rb') as stream:
                stream.seek(getattr(self, 'offset', 0))
                text = stream.read()
                self.offset = max(0, stream.tell() - 256)
            if match := FATAL.search(text):
                self.trip(match[0][:200].decode(errors='replace'))

    def run(self):
        try:
            while not self.done.wait(0.1) and not self.reason:
                self.check(self.owner.now())
        except Exception as error:
            self.trip('supervision failed: %s' % error)

    def ensure(self):
        if self.reason:
            raise Stop(self.reason)

    def finish(self):
        self.done.set()
        self.join(5)
        if self.is_alive():
            return 'safety monitor failed to stop'
        self.check(self.owner.now())
        return self.reason
