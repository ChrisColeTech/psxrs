"""The steps of a lift scenario's quiet run: the screen route, then the scenario's steps, with the
run's checks between every action. The owner's window rules (2026-12-01): quiet mode drops the
user's keys, clicks and pads before the game, so a change of test_run_used is only logged and the
run goes on; our window coming to the front is noted for the timings.
"""
import time

import play_control
import play_controls
import play_activity
import play_capture_retry
import play_gpu
import play_screens
import play_steps
import quiet_play
from play_watch import End, Load, Stop, Watch

TICK = 0.25
STATUS_EVERY = 10.0
PRESS_SETTLE = 2.5
# No capture is asked for this close to the time limit: its reply could not come in time.
CAPTURE_MARGIN = 1.0


class QuietRun(Watch, play_steps.Run):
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
        # Seconds between watch captures: a PS5 capture can stall the guest for seconds (S1).
        self.watch_every = float(scenario.get('watch_every', 5.0))
        self.route_result = dict(required=bool(self.route), verdict='pending' if self.route
                                 else 'not-required', stage=None, completed=0)

    def now(self):
        return time.monotonic() - self.started

    def say(self, text):
        print('%s %7.1f %s' % (time.strftime('%H:%M:%S'), self.now(), text), flush=True)
        self.note(say=text)

    def check(self):
        if self.now() >= self.limit:
            if self.mute:
                raise Stop('overall deadline with missing status')
            raise End('the time limit')
        if self.watcher and self.watcher.found:
            raise Stop('ANOTHER GAME OR TEST ON GPU 1: %s' % self.watcher.found)
        if self.process.poll() is not None:
            raise Stop('the player ended with exit code %s' % self.process.poll())
        if quiet_play.foreground()[1] == self.process.pid and not self.front_seen:
            self.front_seen = True
            self.say('OUR WINDOW WAS ACTIVATED (in front): noted for the timings')
        reply = self.control('status', min(2, max(0, self.limit - self.now())))
        status = dict(line.split(' ', 1) for line in (reply or '').splitlines() if ' ' in line)
        if self.now() >= self.limit:
            # A status asked for just before the limit gets almost no time to answer: only a
            # player that had already stopped answering fails the run (f3-reads, 2026-12-04).
            if self.mute and (not status or 'frame' not in status):
                raise Stop('overall deadline with missing status')
            raise End('the time limit')
        if not status or 'frame' not in status:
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
                raise Stop('the game stopped')

    def wait(self, seconds):
        end = self.now() + seconds
        while self.now() < end:
            self.check()
            time.sleep(TICK)

    def settle(self, seconds):
        self.wait(seconds)

    def capture(self, name):
        """A pipe capture in the run's own captures folder, and its scores (none before the
        title's first frame: the player's own page is not the game's). None is asked for in the
        run's last second, and one whose reply the time limit cut off is not taken: both end
        the run at its time limit instead of failing it (F4 runs, 2026-12-04)."""
        if self.limit - self.now() < CAPTURE_MARGIN:
            self.note(capture_skipped=name, why='the last second of the run')
            raise End('the time limit')
        self.shots += 1
        file = 'captures\\%03d-%s.png' % (self.shots, play_steps.shot_file(name))
        requested, frames_before = self.now(), self.frames
        reply = self.control('capture %s' % file, 20)
        path = self.game / file
        if reply is None and self.now() >= self.limit:
            self.note(capture_not_taken=str(path.relative_to(self.folder)),
                      requested_at=requested, why='the time limit came before its reply')
            raise End('the time limit')
        if play_capture_retry.timed_out(reply):
            # A slow game is not a hung one: retried once (play_capture_retry).
            reply = play_capture_retry.retry(self, file, path, frames_before, Stop)
        self.note(capture=str(path.relative_to(self.folder)), capture_kind='legacy-game-fallback',
                  status_frame_before=frames_before, captured_frame_id=None,
                  requested_at=requested, reply_at=self.now(), reply=reply)
        if reply is None or reply.startswith('error') or not path.is_file():
            raise Stop('required capture %s failed: %s' % (file, reply))
        if self.matcher is None or self.frames < 1:
            return path, {}
        self.matcher.timeout = min(20, max(0, self.limit - self.now()))
        return path, self.matcher.score(path)

    def shot(self, name):
        self.capture(name)

    def press(self, button, why):
        self.check()
        if self.mute:
            raise Stop('required route status unavailable; press withheld')
        try:
            reply = self.control('press %s%s' % (button, self.hold))
            self.say('PRESS %s (%s): %s' % (button, why, reply))
            if not reply or not reply.startswith('pressed '):
                raise Stop('required route press response missing/rejected: %r' % reply)
            self.wait(PRESS_SETTLE)
        finally:
            # C2 run: a 0.5 s budget lost a release reply during a frame stall. Releasing is
            # idempotent, so a missing reply is asked once more before the route stops.
            reply = self.control('release ' + button, 2.0)
            if not reply:
                reply = self.control('release ' + button, 2.0)
            if not reply or not reply.startswith('released '):
                raise Stop('required route release response missing/rejected: %r' % reply)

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
        else:
            self.check()
            super().step(word, rest, step)

    def execute(self):
        self.note(started=str(self.process.args[0]), pid=self.process.pid)
        self.land()
        if self.route:
            routed = play_screens.drive(self, self.route, self.dialog)
            if not routed:
                if self.controlled:
                    observation = self.controlled.get('mode') == 'observation'
                    play_activity.Activity(observation_only=observation).save(
                        self.folder, 'inconclusive: required menu/story route failed')
                return 'required route failed; no later steps sent'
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
