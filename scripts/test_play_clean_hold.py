"""Mocked Windows watch with the real step, operator, status, capture and guard paths."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

import play_lift_run
import play_supervise
from play_watch import End, Stop

ENV = dict(PSXRS_DIAG_GROUP_CLOCK='1', PSXRS_LIFT_PROGRESS='1',
           PSXRS_DIAG_PAD_READS='1', PSXRS_GPU_BUS='02')
WALK = 'clean-hold LUp~28'
NEON = 'clean-hold Circle+LUp~28'
PAD = 'Snapshot { buttons: {%s}, axes: Axes { left: (128, %d), right: (128, 128), l2: 0, r2: 0 } }'


class Rig(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        folder = Path(tmp.name)
        (folder / 'game' / 'captures').mkdir(parents=True)
        self.t, self.presents = 100., 10
        self.press_at, self.duration, self.override = None, None, None
        self.circle, self.advance = False, True
        self.calls = []
        self.hook = lambda line: None
        self.enterContext(patch('play_lift_run.Load'))
        self.enterContext(patch('quiet_play.foreground', return_value=(0, 0)))
        self.enterContext(patch('play_supervise.enabled', return_value=True))
        self.enterContext(patch('play_control.pipe', side_effect=self.pipe))
        self.enterContext(patch('time.sleep', side_effect=self.sleep))
        self.clock = Mock(hz=10_000_000)
        self.clock.sample.side_effect = self.sample
        self.enterContext(patch('play_group_clock.Clock', return_value=self.clock))
        process = Mock(pid=123)
        process.poll.return_value = None
        watcher = Mock(player=123, found=None)
        watcher.is_alive.return_value = True
        run = self.run = play_lift_run.QuietRun(folder, process, [], 900, {}, watcher)
        self.addCleanup(run.events.close)
        run.enable_group_clock('fl60-restore-probe', ENV)
        run.now = lambda: self.t
        run.current_step = 'watch'
        run.next_status = 1000
        run.deadline = Mock(process=process, forced=False, timer_fired=None)
        run.deadline.remaining.side_effect = lambda: run.limit - self.t
        run.guard = play_supervise.Guard(run)
        run.guard.is_alive = Mock(return_value=True)
        self.commands(WALK)

    def sample(self):
        tick = round((self.t + 500) * self.clock.hz)
        return dict(ticks_before=tick, ticks_after=tick, hz=self.clock.hz, perf_ns=tick * 100)

    def commands(self, *lines):
        self.run.commands.write_text('\n'.join(lines) + '\n', encoding='utf-8')

    def events(self):
        return [json.loads(line) for line in (self.run.folder / 'steps.jsonl').read_text(
            encoding='utf-8').splitlines()]

    def sleep(self, seconds):
        self.t += seconds

    def pipe(self, pid, line, timeout, sock_dir=None):
        self.assertEqual(pid, 123)
        self.calls.append(line)
        self.t += 0.01
        replacement = self.hook(line)
        if replacement is not None:
            return replacement
        if line == 'status':
            if self.advance:
                self.presents += 1
            active = self.press_at is not None and self.t - self.press_at < self.duration
            pad = PAD % ('Circle' if active and self.circle else '', 0 if active else 128)
            return (f'frame {self.presents}\nlifecycle running\n'
                    f'accepted_presents {self.presents}\neffective_input {pad}')
        if line.startswith('capture '):
            path = self.run.game / line[8:]
            path.touch()
            return str(path)
        if line.startswith('press '):
            self.press_at = self.t
            requested = float(line.split('~')[1])
            self.duration = self.override if self.override is not None else requested
            self.circle = 'Circle' in line
            return 'pressed ' + ('Circle+' if self.circle else '') + 'left stick y 0'
        self.assertEqual(line, 'quit')
        return 'quitting'

    def reject(self):
        with self.assertRaises(Stop):
            self.run.operator()
        self.assertIsNone(self.run.clean_probe)
        self.assertFalse(any('clean_after' in line for line in self.calls))
        self.assertFalse(any(e.get('clean_hold') == 'complete' for e in self.events()))


class Flow(Rig):
    def test_watch_neon_only_status_between_press_and_proven_post_then_end(self):
        self.commands(NEON)
        original = self.sleep

        def end_after_probe(seconds):
            original(seconds)
            if self.press_at and self.run.clean_probe is None:
                self.commands(NEON, 'end')

        with patch('time.sleep', side_effect=end_after_probe), self.assertRaises(End):
            self.run.watch()
        actions = [s for s in self.calls if s != 'status']
        self.assertEqual(len(actions), 3)
        self.assertIn('clean_before', actions[0])
        self.assertEqual(actions[1], 'press Circle+LUp~28')
        self.assertIn('clean_after', actions[2])
        self.assertGreater(self.calls.count('status'), 100)
        self.assertEqual(self.run.pending, {'Circle+LUp'})
        self.assertEqual(self.run.sent, 2)
        events = self.events()
        self.assertTrue(all('qpc_request' in e and 'qpc_reply' in e for e in events if 'ctl' in e))
        notes = [e for e in events if 'clean_hold' in e]
        neutral, = [e for e in notes if e['clean_hold'] == 'neutral']
        lower, upper = neutral['release_qpc_ns']
        actual = (self.press_at + 500 + self.duration) * 1e9
        self.assertLess(lower, actual)
        self.assertGreaterEqual(upper, actual)
        self.assertLess(upper - lower, 1e9)
        self.assertEqual(notes[-1]['clean_hold'], 'complete')
        self.assertEqual(notes[-2]['effective_input'], PAD % ('', 128))
        self.assertGreater(notes[-2]['accepted_presents'], notes[-4]['accepted_presents'])

    def test_walk_after_expired_ack_does_not_clear_cleanup_or_allow_second_hold(self):
        self.commands('press LUp~1')
        self.run.operator()
        self.assertEqual(self.run.shots, 4)
        self.commands('press LUp~1', WALK)
        self.run.operator()
        self.assertEqual(self.calls.count('press LUp~28'), 1)
        self.assertEqual(self.run.pending, {'LUp'})
        self.commands('press LUp~1', WALK, NEON)
        with self.assertRaises(Stop):
            self.run.operator()
        self.assertEqual(sum(s.startswith('press ') for s in self.calls), 2)

    def test_default_press_still_has_three_after_shots_and_end(self):
        self.run.clean_enabled = False
        self.run.group_clock = None
        self.commands('press LUp~1', 'end')
        with self.assertRaises(End):
            self.run.operator()
        self.assertEqual(self.run.shots, 4)
        self.assertEqual(sum('after.png' in s for s in self.calls), 3)
        self.assertFalse(any('qpc_request' in e or 'clean_hold' in e for e in self.events()))

    def test_missing_first_active_status_trips_once_no_later_control(self):
        def miss(line):
            if self.press_at and line == 'status':
                raise TimeoutError('miss')

        self.hook = miss
        self.reject()
        self.assertIn('missing', self.run.guard.reason)
        self.assertEqual(self.calls[-3:], ['press LUp~28', 'status', 'quit'])
        self.assertEqual(self.calls.count('quit'), 1)

    def test_stall_leaves_watchdog_armed(self):
        self.hook = lambda line: setattr(self, 'advance', False) if self.press_at else None
        self.reject()
        self.assertIsNotNone(self.press_at)
        self.assertLess(self.t - self.press_at, 5)
        self.assertEqual(self.run.shots, 1)

    def test_explicit_interruption_does_not_become_successful_watch_end(self):
        def interrupt(line):
            if self.press_at:
                raise End('the time limit')

        self.hook = interrupt
        self.reject()
        self.assertEqual(self.run.pending, {'LUp'})
