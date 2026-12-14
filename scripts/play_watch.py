"""Quiet-run machine observations and optional operator capture probes."""
import ctypes
import os
import time

import play_gpu
import play_host
import play_steps


class Stop(Exception):
    """A required operation failed."""


class End(Exception):
    """The planned observation ended."""


class Load:
    """The machine's CPU load: Windows' total against idle kernel/user ticks; macOS's
    1-minute load average over the core count (the harness's line is information only)."""

    def __init__(self):
        self.last = self.read()

    @staticmethod
    def read():
        if play_host.MAC:
            return (0, 0)
        parts = [ctypes.c_ulonglong() for _ in range(3)]
        ctypes.WinDLL('kernel32').GetSystemTimes(*[ctypes.byref(part) for part in parts])
        idle, kernel, user = (part.value for part in parts)
        return idle, kernel + user

    def percent(self):
        if play_host.MAC:
            cores = os.cpu_count() or 1
            return round(100 * os.getloadavg()[0] / cores)
        now = self.read()
        idle, total = now[0] - self.last[0], now[1] - self.last[1]
        self.last = now
        return round(100 * (1 - idle / total)) if total else 0


class Watch:
    def operator(self):
        if not self.commands.is_file():
            return
        lines = self.commands.read_text(encoding='utf-8').splitlines()
        queued = lines[self.sent:]
        if any('clean-hold' in line for line in queued):
            import play_clean_hold
            play_clean_hold.execute(self, lines)
            return True
        for line in queued:
            self.sent += 1
            if line.strip() == 'end':
                raise End('asked to end')
            if not line.startswith('press '):
                self.say('not a command: %s' % line)
                continue
            before = self.capture('before')
            self.check()
            play_steps.Run.step(self, 'press', line[6:], line)
            if self.clean_enabled:
                if not hasattr(self, 'operator_acks'):
                    self.operator_acks = []
                self.operator_acks.append((line, self.now()))
            for delay in (0.4, 1.0, 1.5):
                self.wait(delay)
                after = self.capture('after')
                self.say('captured %s after %s' % (after.name, before.name))

    def watch(self):
        due = 0.0
        while True:
            self.check()
            if self.operator():  # The clean hold just took its validated post-shot.
                due = self.now() + self.watch_every
            if self.now() >= due:
                due = self.now() + getattr(self, 'watch_every', 5.0)
                path = self.capture('watch')
                self.say('watch %s frames %d' % (path.name, self.frames))
            time.sleep(0.25)

    def land(self, limit=play_gpu.LAND_LIMIT):
        output, why = self.folder / 'player.out.txt', 'not looked at'
        while self.now() < limit:
            self.check()
            try:
                done, why = play_gpu.landed(*self.reader(), self.process.pid,
                                           output.read_text(encoding='utf-8', errors='replace'))
            except OSError as error:
                done, why = False, str(error)
            if done and why is None:
                self.say('on the granted card (%s) by the log and nvidia-smi' % play_gpu.LOG_BUS)
                return
            if done:
                break
            time.sleep(1.0)
        raise Stop('NOT ON THE GRANTED CARD (%s): %s' % (play_gpu.LOG_BUS, why))
