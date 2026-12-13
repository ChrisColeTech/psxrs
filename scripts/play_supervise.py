"""Opt-in Windows lift fail-stop. The timer also runs during pipe calls and captures."""
import os
import re
import threading

import play_control
from play_watch import Stop

WINDOWS = os.name == 'nt'
FLAG = 'PSXRS_FL60_SUPERVISE'
DISCOVERY = 'PSXRS_FL60_CACHE_DISCOVERY'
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

    def capture_poll(self, now):
        """Budget for one last status if a shot risks hiding progress across the deadline."""
        remaining = self.until - now
        if remaining <= 0:
            self.trip('presentation progress lost')
            self.ensure()
        return remaining if remaining <= 1.0 else None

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


def discovering():
    return enabled() and os.environ.get(DISCOVERY) == '1'


def discovery_run(name, arguments, bus):
    if not discovering():
        return False
    if (name != 'fl60-speed' or arguments.label != 'fl60-discover'
            or bus != '00000000:02:00.0' or arguments.env != ['PSXRS_GPU_BUS=02']):
        raise SystemExit('cache discovery requires fl60-speed on 02, label fl60-discover, no --env')
    return True


def supervise(run, discovery, spawned_unix):
    run.guard = Discovery(run, spawned_unix) if discovery else Guard(run)
    run.guard.start()
    run.note(supervision=('cache discovery: first missed status, 4 s idle or 30 s no present'
                          if discovery else 'first missed status or presentation deadline'))


class Discovery(Guard):
    """Only the discovery run may count a burst of completed pipeline builds as work."""
    WAVE = re.compile(rb'in the frame: wave pipeline created at its dispatch at unix ms '
                      rb'([0-9]{13}), [0-9]+\.[0-9] ms\r?\n')
    CAP = 30.0
    FRESH = 0.5  # Five watchdog ticks; never credit backlog at its read time.

    def capture_poll(self, now):
        return None  # Discovery has its own pipeline-work clock and command cadence.

    def __init__(self, run, spawned_unix):
        super().__init__(run)
        self.spawned = spawned_unix
        self.progress = threading.Lock()
        self.cursor = 0
        self.last = None
        self.present_at = self.until - STALL
        self.completions = 0

    def status_fields(self, fields, now):
        with self.progress:
            old = self.present
            super().status_fields(fields, now)
            if self.present > old:
                self.present_at, self.last = now, None

    def check(self, now):
        with self.progress:
            # Check the original deadline and fatal latch first. A late read cannot revive it.
            if now >= self.present_at + self.CAP:
                self.trip('no presentation progress for 30 s during cache discovery')
            super().check(now)
            if self.reason:
                return
            with (self.owner.folder / 'player.out.txt').open('rb') as stream:
                stream.seek(self.cursor)
                for line in stream:
                    if not line.endswith(b'\n'):
                        break
                    self.cursor += len(line)
                    match = self.WAVE.fullmatch(line)
                    if not match:
                        continue
                    at = int(match[1]) / 1000 - self.spawned
                    if at <= self.present_at or not 0 <= now - at <= self.FRESH:
                        continue
                    if self.last is not None:
                        if at <= self.last:
                            continue
                        self.until = min(at + STALL, self.present_at + self.CAP)
                    self.last = at
                    self.completions += 1
