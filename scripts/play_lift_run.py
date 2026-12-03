"""The steps of a lift scenario's quiet run: the screen route, then the scenario's steps, with the
run's checks between every action. The owner's window rules (2026-12-01): quiet mode drops the
user's keys, clicks and pads before the game, so a change of test_run_used is only logged and the
run goes on; our window coming to the front is noted for the timings.
"""
import ctypes
import time
from pathlib import Path

import play_control
import play_controls
import play_activity
import play_gpu
import play_screens
import play_steps
import quiet_play

TICK = 0.25
STATUS_EVERY = 10.0
WATCH_EVERY = 5.0
PRESS_SETTLE = 2.5
AROUND = (0.4, 1.0, 1.5)


class Stop(Exception):
    """The run cannot go on: the player ended, or GPU 1 became busy."""


class End(Exception):
    """The run's planned end: the limit, `end` in commands.txt, or the game stopped by name."""


class Load:
    """The machine's CPU load since the last reading, in percent."""

    def __init__(self):
        self.last = self.read()

    @staticmethod
    def read():
        parts = [ctypes.c_ulonglong() for _ in range(3)]
        ctypes.WinDLL('kernel32').GetSystemTimes(*[ctypes.byref(part) for part in parts])
        idle, kernel, user = (part.value for part in parts)
        return idle, kernel + user

    def percent(self):
        now = self.read()
        idle, total = now[0] - self.last[0], now[1] - self.last[1]
        self.last = now
        return round(100 * (1 - idle / total)) if total else 0


class QuietRun(play_steps.Run):
    def __init__(self, folder, process, steps, seconds, scenario, matcher, watcher):
        super().__init__(folder, process, steps, seconds)
        self.game, self.matcher, self.watcher = folder / 'game', matcher, watcher
        self.route, self.dialog = scenario.get('route', []), scenario.get('dialog', {})
        # How long a press is held: a title that draws few frames a second needs it longer
        # than a frame, and one that repeats a held button needs it short (Tetris: 0.3 s).
        self.hold = press_hold(scenario)
        self.commands, self.sent = folder / 'commands.txt', 0
        self.frames, self.used, self.front_seen, self.mute = -1, '0', False, False
        self.next_status, self.load, self.log_at = 0.0, Load(), 0
        self.reader, self.gpu_text = play_gpu.look, play_gpu.memory
        self.controlled = scenario.get('controlled')

    def now(self):
        return time.monotonic() - self.started

    def say(self, text):
        print('%s %7.1f %s' % (time.strftime('%H:%M:%S'), self.now(), text), flush=True)
        self.note(say=text)

    def check(self):
        if self.watcher and self.watcher.found:
            raise Stop('ANOTHER GAME OR TEST ON GPU 1: %s' % self.watcher.found)
        if self.process.poll() is not None:
            raise Stop('the player ended with exit code %s' % self.process.poll())
        if quiet_play.foreground()[1] == self.process.pid and not self.front_seen:
            self.front_seen = True
            self.say('OUR WINDOW WAS ACTIVATED (in front): noted for the timings')
        status = quiet_play.fields(self.process.pid)
        if status is None:
            if not self.mute:
                self.say('the player does not answer its status')
            self.mute = True
            return
        self.mute = False
        if status.get('test_run_used', '0') != self.used:
            self.used = status.get('test_run_used', '0')
            self.say('test_run_used %s focused %s (dropped events; the run goes on)' % (
                self.used, status.get('focused')))
        self.frames = int(status.get('frame', '0') or 0)
        if self.now() >= self.limit:
            raise End('the time limit')
        if self.now() >= self.next_status:
            self.next_status = self.now() + STATUS_EVERY
            load = self.load.percent()
            self.note(load=load, frame=self.frames, fps=status.get('fps'))
            self.say('load %d%% frame %d fps %s gpu1 %s' % (
                load, self.frames, status.get('fps'), self.gpu_text()))
        self.look_for_stop()

    def look_for_stop(self):
        """A stop the game's log names ends the run: "[front ...] run: Stopped: ..."."""
        log = self.game / 'run.log'
        if not log.is_file():
            return
        with log.open('rb') as stream:
            stream.seek(self.log_at)
            text = stream.read()
        self.log_at += text.rfind(b'\n') + 1
        for line in text.decode('utf-8', 'replace').splitlines():
            if '] run: ' in line and 'Running the game' not in line:
                self.say('GAME STOPPED: %s' % line)
                self.capture('stopped')
                raise End('the game stopped')

    def wait(self, seconds):
        end = self.now() + seconds
        while self.now() < end:
            self.check()
            time.sleep(TICK)

    def settle(self, seconds):
        self.wait(seconds)

    def capture(self, name):
        """A pipe capture in the run's own captures folder, and its scores (none before the
        title's first frame: the player's own page is not the game's)."""
        self.shots += 1
        file = 'captures\\%03d-%s.png' % (self.shots, play_steps.shot_file(name))
        reply = self.control('capture %s' % file, 20)
        path = self.game / file
        if reply is None or reply.startswith('error') or not path.is_file():
            self.say('capture %s: %s' % (file, reply))
            return path, {}
        if self.matcher is None or self.frames < 1:
            return path, {}
        return path, self.matcher.score(path)

    def shot(self, name):
        self.capture(name)

    def press(self, button, why):
        self.check()
        if self.controlled and self.mute:
            raise Stop('controlled route status unavailable; press withheld')
        try:
            reply = self.control('press %s%s' % (button, self.hold))
            self.say('PRESS %s (%s): %s' % (button, why, reply))
            if self.controlled and (not reply or not reply.startswith('pressed ')):
                raise Stop('controlled route press response missing/rejected: %r' % reply)
            self.wait(PRESS_SETTLE)
        finally:
            if self.controlled:
                reply = self.control('release ' + button)
                if not reply or not reply.startswith('released '):
                    raise Stop('controlled route release response missing/rejected: %r' % reply)

    def step(self, word, rest, step):
        if word == 'controlled':
            if not self.controlled:
                raise Stop('controlled step has no observer configuration')
            try:
                play_controls.drive(self, self.controlled)
            except play_controls.Inconclusive as error:
                raise Stop('controlled evidence inconclusive: %s' % error) from error
        elif word == 'watch':
            self.watch()
        elif word == 'press':
            self.check()
            self.say('STEP %s: %s' % (step, self.control(step)))
        else:
            super().step(word, rest, step)

    def operator(self):
        """Lines added to commands.txt: `end`, or a press sent with captures around it."""
        if not self.commands.is_file():
            return
        lines = self.commands.read_text(encoding='utf-8').splitlines()
        for line in lines[self.sent:]:
            self.sent += 1
            if line.strip() == 'end':
                raise End('asked to end')
            if not line.startswith('press '):
                self.say('not a command: %s' % line)
                continue
            before, _ = self.capture('before')
            self.check()
            self.say('OPERATOR %s: %s' % (line, self.control(line)))
            for delay in AROUND:
                self.wait(delay)
                after, _ = self.capture('after')
                self.say('captured %s after %s' % (after.name, before.name))

    def watch(self):
        """Captures every 5 s and sends commands.txt's lines, until the run's end."""
        due = 0.0
        while True:
            self.check()
            self.operator()
            if self.now() >= due:
                due = self.now() + WATCH_EVERY
                path, scores = self.capture('watch')
                self.say('watch %s frames %d mean %s' % (path.name, self.frames,
                                                         scores.get('mean')))
            time.sleep(TICK)

    def land(self, limit=play_gpu.LAND_LIMIT):
        """Within `limit` s of the start, our player must be on bus 04 by its log and nvidia-smi."""
        output, why = self.folder / 'player.out.txt', 'not looked at'
        while self.now() < limit:
            self.check()
            try:
                done, why = play_gpu.landed(*self.reader(), self.process.pid, Path(output).read_text(
                    encoding='utf-8', errors='replace'))
            except OSError as error:
                done, why = False, str(error)
            if done and why is None:
                self.say('on GPU 1 (bus 04) by the log and nvidia-smi')
                return
            if done:
                break
            time.sleep(1.0)
        raise Stop('NOT ON GPU 1: %s' % why)

    def execute(self):
        self.note(started=str(self.process.args[0]), pid=self.process.pid)
        self.land()
        if self.route:
            routed = play_screens.drive(self, self.route, self.dialog)
            if self.controlled and not routed:
                play_activity.Activity(observation_only=self.controlled.get('mode') == 'observation').save(
                    self.folder, 'inconclusive: required menu/story route failed')
                return 'required controlled route failed; no probe input sent'
        return super().execute()


def press_hold(scenario):
    """The press's hold suffix: the scenario's `hold` in seconds, or the harness's default."""
    hold = scenario.get('hold')
    if hold is None:
        return play_screens.PRESS_HOLD
    if not 0 < float(hold) <= 5:
        raise ValueError('hold must be more than 0 and at most 5 s, not %r' % hold)
    return '~%g' % float(hold)


def quit_now(pid, note):
    """The watcher's answer to a busy GPU 1: our player is asked to quit at once."""
    try:
        note('GPU 1 busy: quit: %s' % play_control.pipe(pid, 'quit', 5.0).strip())
    except (OSError, TimeoutError) as error:
        note('GPU 1 busy: quit: %s' % error)
