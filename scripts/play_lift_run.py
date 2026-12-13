"""The steps of a lift scenario's quiet run, with the run's checks between every action: a timed
sequence of presses, waits and screenshots, like nxrs's harness. The harness drives the game
and takes pictures; it reads no pixels, and an agent reads the contact sheets (owner,
2026-12-04). The owner's window rules (2026-12-01): quiet mode drops the user's keys, clicks and
pads before the game, so window use is only logged and the run goes on.
"""
import time

import play_control
import play_capture_retry
import play_gpu
import play_host
import play_scout
import play_steps
import quiet_play
from play_watch import End, Load, Stop, Watch

TICK = 0.25
STATUS_EVERY = 10.0
# No capture is asked for this close to the time limit: its reply could not come in time.
CAPTURE_MARGIN = 1.0


class QuietRun(Watch, play_steps.Run):
    guard = None

    def control(self, line, timeout=10):
        guard = self.guard if not self.cleaning else None
        if guard:
            guard.ensure()
            timeout = min(timeout, 2 if line == 'status' else 4)
        reply = super().control(line, timeout)
        if guard:
            if line == 'status':
                guard.status(reply, self.now())
            elif not reply or reply.startswith('error') or play_capture_retry.timed_out(reply):
                guard.trip('failed command: %s' % line)
            guard.ensure()
        return reply

    def __init__(self, folder, process, steps, seconds, scenario, watcher):
        game = folder / 'game'
        super().__init__(folder, process, steps, seconds, play_host.socket_dir(game))
        self.game, self.watcher = game, watcher
        self.source_probe = scenario.get('source_probe') is True
        self.commands, self.sent = folder / 'commands.txt', 0
        self.frames, self.used, self.front_seen, self.mute = -1, '0', False, False
        self.next_status, self.load, self.log_at = 0.0, Load(), 0
        self.reader, self.gpu_text = play_gpu.look, play_gpu.memory
        # Seconds between watch captures: a PS5 capture can stall the guest for seconds (S1).
        self.watch_every = float(scenario.get('watch_every', 5.0))

    def now(self):
        return time.monotonic() - self.started

    def say(self, text):
        print('%s %7.1f %s' % (time.strftime('%H:%M:%S'), self.now(), text), flush=True)
        self.note(say=text)

    def status(self, timeout):
        reply = self.control('status', timeout)
        return dict(line.split(' ', 1) for line in (reply or '').splitlines() if ' ' in line)

    def check(self):
        if self.now() >= self.limit:
            if self.mute:
                raise Stop('overall deadline with missing status')
            raise End('the time limit')
        if self.watcher and self.watcher.found:
            raise Stop('ANOTHER GAME OR TEST ON THE GRANTED CARD: %s' % self.watcher.found)
        if self.process.poll() is not None:
            raise Stop('the player ended with exit code %s' % self.process.poll())
        if quiet_play.foreground()[1] == self.process.pid and not self.front_seen:
            self.front_seen = True
            self.say('our window was activated (in front): information only')
        status = self.status(min(2, max(0, self.limit - self.now())))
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
                if self.guard:
                    self.guard.trip(line)
                    raise Stop(line)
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
        """A pipe capture in the run's own captures folder, for the contact sheets. None is
        asked for in the run's last second, and one whose reply the time limit cut off is not
        taken: both end the run at its time limit instead of failing it (F4 runs, 2026-12-04)."""
        now = self.now()
        if self.guard and not self.cleaning and self.limit - now >= CAPTURE_MARGIN:
            # Same command thread as the shot. The watchdog keeps running during both calls.
            budget = self.guard.capture_poll(now)
            if budget is not None:
                self.frames = int(self.status(budget)['frame'])
                now = self.now()
        if self.limit - now < CAPTURE_MARGIN:
            self.note(capture_skipped=name, why='the last second of the run')
            raise End('the time limit')
        self.shots += 1
        file = play_host.path('captures', '%03d-%s.png' % (self.shots, play_steps.shot_file(name)))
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
        return path

    def shot(self, name):
        self.capture(name)

    def step(self, word, rest, step):
        if word == 'watch':
            self.watch()
        elif word in ('checkpoint', 'scout-neon'):
            self.check()
            if word == 'checkpoint':
                play_scout.checkpoint(self, rest)
            else:
                play_scout.neon(self)
        else:
            self.check()
            super().step(word, rest, step)

    def execute(self):
        self.note(started=str(self.process.args[0]), pid=self.process.pid)
        self.land()
        return super().execute()


def quit_now(pid, note, sock_dir=None):
    """The watcher's answer to a busy card: our player is asked to quit at once, at its control
    endpoint (`sock_dir`: the run's socket folder on macOS, `play_host.socket_dir`)."""
    try:
        note('card busy: quit: %s' % play_control.pipe(pid, 'quit', 5.0, sock_dir).strip())
    except (OSError, TimeoutError) as error:
        note('card busy: quit: %s' % error)
