"""Synthetic clock, pipe and operator; no player, desktop or device."""
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import play
import play_lift_run
import play_preflight
import play_scout
import play_steps
from play_watch import Stop


class Scout(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        folder = Path(temp.name)
        self.route = play.load_scenarios()['fl60-restore-scout']
        self.enterContext(patch('play_lift_run.Load'))
        run = self.run_steps = play_lift_run.QuietRun(
            folder, Mock(pid=42, args=['player']), play_steps.expand(self.route['steps']),
            360, self.route, None)
        self.addCleanup(run.events.close)
        run.process.poll.return_value = None
        self.clock = 0
        run.now = lambda: self.clock
        run.wait = lambda delay: setattr(self, 'clock', self.clock + max(0, delay))
        run.say, run.check, run.land = Mock(), Mock(), Mock()
        run.capture = Mock(side_effect=lambda name: folder / (name + '.png'))
        self.lines = []

        def pipe(pid, line, timeout, sock):
            self.lines.append((line, self.clock))
            return 'released buttons' if line.startswith('release ') else 'pressed buttons'

        self.pipe = self.enterContext(patch('play_control.pipe', side_effect=pipe))

    def acknowledge(self, message):
        with self.run_steps.commands.open('a', encoding='utf-8') as stream:
            stream.write(message.split('append exactly: ')[1] + '\n')

    def test_only_fresh_operator_lines_drive_complete_sequence(self):
        run = self.run_steps
        run.say.side_effect = self.acknowledge
        self.assertIsNone(run.execute())
        self.assertEqual(run.steps_done, len(run.steps))
        self.assertEqual([line for line, _ in self.lines], [
            'status', 'press Cross~0.18', 'press RLeft~0.20', 'press RUp~0.20',
            'press RLeft~0.24', 'press RUp~0.16', 'press LUp~12', 'press Circle+LUp',
            'release Circle+LUp'])
        self.assertEqual(self.lines[-1][1] - self.lines[-2][1], 36)
        self.assertNotIn('Circle+LUp', run.pending)
        shots = [call.args[0] for call in run.capture.call_args_list]
        self.assertEqual(shots[shots.index('move'):], [
            'move', 'stopped', 'Circle', 'neon-5', 'neon-10', 'neon-15', 'neon-20',
            'neon-25', 'neon-30', 'speed-stop', 'neutral'])

    def test_wrong_nonce_watch_commands_and_queued_lines_cannot_press(self):
        run = self.run_steps
        for text in ('ack Continue Continue.png old\n', 'end\n', 'press Cross\n'):
            run.commands.write_text(text, encoding='utf-8')
            with self.assertRaisesRegex(Stop, 'invalid'):
                run.execute()
        run.commands.unlink()
        run.say.side_effect = lambda msg: (self.acknowledge(msg), self.acknowledge(msg))
        with self.assertRaisesRegex(Stop, 'invalid'):
            run.execute()
        self.assertTrue(all(line == 'status' for line, _ in self.lines))

    def test_timeout_checks_status_and_does_not_complete_step(self):
        run = self.run_steps
        with self.assertRaisesRegex(Stop, 'timeout'):
            run.execute()
        self.assertEqual(run.steps_done, 1)
        self.assertGreater(run.check.call_count, 30)
        self.assertEqual(self.clock, 34 + play_scout.ACK_SECONDS)
        self.assertEqual(self.lines, [('status', 0)])

    def test_replaying_a_confirmed_gate_cannot_advance(self):
        run = self.run_steps
        run.say.side_effect = self.acknowledge
        play_scout.checkpoint(run, 'Continue')
        duplicate = run.commands.read_text(encoding='utf-8')
        run.commands.write_text(duplicate * 2, encoding='utf-8')
        run.say.side_effect = None
        with self.assertRaisesRegex(Stop, 'invalid'):
            play_scout.checkpoint(run, 'pier')
        with self.assertRaisesRegex(Stop, 'missing'):
            play_scout.neon(run)
        self.pipe.assert_not_called()

    def test_failed_capture_still_releases_even_with_latched_guard(self):
        run = self.run_steps
        run.confirmed = play_scout.GATES
        run.guard = Mock()

        def fail(name):
            run.guard.ensure.side_effect = Stop('latched')
            raise Stop('capture failed')

        run.capture.side_effect = fail
        with self.assertRaisesRegex(Stop, 'capture failed'):
            play_scout.neon(run)
        self.assertEqual(self.lines, [('press Circle+LUp', 0), ('release Circle+LUp', 5)])

    def test_missing_press_reply_and_refused_release(self):
        run = self.run_steps
        run.confirmed = play_scout.GATES
        self.pipe.side_effect = [TimeoutError(), 'error: refused', 'released buttons']
        with self.assertRaisesRegex(Stop, 'release failed'):
            play_scout.neon(run)
        self.assertIn('Circle+LUp', run.pending)
        self.assertEqual(run.release_inputs(), [])
        self.assertEqual([c.args[1] for c in self.pipe.call_args_list],
                         ['press Circle+LUp', 'release Circle+LUp', 'release Circle+LUp'])

    def test_late_start_never_holds(self):
        self.clock = 340
        self.run_steps.confirmed = play_scout.GATES
        with self.assertRaisesRegex(Stop, 'insufficient'):
            play_scout.neon(self.run_steps)
        self.pipe.assert_not_called()

    def test_probe_reuses_gates_then_waits_for_timed_neutral_before_endpoint(self):
        run = self.run_steps
        route = play.load_scenarios()['fl60-source-probe']
        steps = play_steps.expand(route['steps'])
        self.assertEqual(steps[:-3], run.steps[:-3])
        run.steps = steps
        run.say.side_effect = self.acknowledge
        shots = []

        def capture(name):
            shots.append((name, self.clock))
            return Path(name + '.png')

        run.capture.side_effect = capture
        self.assertIsNone(run.execute())
        line, at = self.lines[-1]
        self.assertEqual(line, 'press Circle+LUp~9')
        self.assertEqual(shots[-3:], [('Circle', at), ('speed-stop', at + 10.5),
                                     ('neutral', at + 13.5)])

    @patch('play_supervise.discovering', return_value=False)
    @patch('play_supervise.enabled', return_value=True)
    def test_draw_modes_only_in_exact_supervised_source_environment(self, enabled, discovery):
        modes = ('PSXRS_DRAW_LRU=1', 'PSXRS_DIAG_DRAW_REPLAY=1')
        for flag, other in (modes, modes[::-1]):
            with self.subTest(flag=flag):
                self.check_draw_mode(enabled, discovery, flag, other)

    def check_draw_mode(self, enabled, discovery, flag, other):
        name = 'fl60-source-probe'
        probe = play.load_scenarios()[name]
        pad, miss = 'PSXRS_DIAG_PAD_READS=1', 'PSXRS_DIAG_SOURCE_MISS=1'
        bus = 'PSXRS_GPU_BUS=02'
        env = [pad, miss, flag, bus]
        args = SimpleNamespace(scenario=name, save_snapshot='private', snapshot_sha256='a' * 64,
                               bus='02', env=env)
        check = play_preflight.unsupported
        self.assertIsNone(check(args, probe))
        for bad in [[pad, flag, bus], [miss, flag, bus], [flag, pad, miss, bus],
                    [pad, miss, flag, flag, bus], [pad, miss, miss, flag, bus],
                    [pad, miss, flag, other, bus], [pad, miss, flag[:-1] + '0', bus],
                    [pad, miss, flag + ' ', bus],
                    [pad, miss, flag.lower(), bus], [pad, miss, 'OTHER=1', bus]]:
            self.assertIsNotNone(check(SimpleNamespace(**{**vars(args), 'env': bad}), probe), bad)
        for key, value in [('seconds', 361), ('bus', '04'), ('save_snapshot', None)]:
            self.assertIsNotNone(check(SimpleNamespace(**{**vars(args), key: value}), probe))
        self.assertIsNotNone(check(args, dict(probe, env=probe['env'] + [flag])))
        self.assertIsNotNone(check(args, dict(probe, frames=False)))
        discovery.return_value = True
        self.assertIsNotNone(check(args, probe))
        discovery.return_value = enabled.return_value = False
        self.assertIsNotNone(check(args, probe))
        enabled.return_value = True
        args.scenario = 'fl60-restore-scout'
        args.env = [pad, flag, bus]
        self.assertIsNotNone(check(args, self.route))
        plain = dict(self.route, steps=[])
        self.assertIsNotNone(check(args, plain))
        args.env = [flag.lower(), bus]
        self.assertIsNotNone(check(args, plain))
        args.env = [bus]
        self.assertIsNotNone(check(args, dict(plain, env=[flag])))

    @patch('play_supervise.discovering', return_value=False)
    @patch('play_supervise.enabled', return_value=True)
    def test_probe_settings_do_not_relax_scout(self, enabled, discovery):
        name = 'fl60-source-probe'
        probe = play.load_scenarios()[name]
        env = ['PSXRS_DIAG_PAD_READS=1', 'PSXRS_DIAG_SOURCE_MISS=1', 'PSXRS_GPU_BUS=02']
        args = SimpleNamespace(scenario=name, save_snapshot='private', snapshot_sha256='a' * 64,
                               bus='02', env=env)
        check = play_preflight.unsupported
        self.assertIsNone(check(args, probe))
        self.assertIsNotNone(check(args, self.route))
        self.assertIsNotNone(check(args, dict(probe, env=probe['env'] + ['OTHER=1'])))
        self.assertIsNotNone(check(args, dict(probe, frames=False)))
        for key, value in [('scenario', 'fl60-restore-scout'), ('bus', '04'), ('seconds', 361),
                           ('save_snapshot', None), ('env', env[1:]), ('env', env[::2]),
                           ('env', env + env[:1]), ('env', env + ['PSXRS_GPU_BUS=04'])]:
            changed = SimpleNamespace(**{**vars(args), key: value})
            self.assertIsNotNone(check(changed, probe), (key, value))
        discovery.return_value = True
        self.assertIsNotNone(check(args, probe))
        discovery.return_value = enabled.return_value = False
        self.assertIsNotNone(check(args, probe))

    @patch('play_supervise.discovering', return_value=False)
    @patch('play_supervise.enabled', return_value=True)
    def test_requires_strict_guard_and_scout_settings(self, enabled, discovery):
        args = SimpleNamespace(save_snapshot='private', snapshot_sha256='a' * 64, bus='02',
                               env=['PSXRS_DIAG_PAD_READS=1', 'PSXRS_GPU_BUS=02'])
        self.assertIsNone(play_preflight.unsupported(args, self.route))
        for key, value in [('bus', '04'), ('env', []), ('seconds', 361)]:
            changed = SimpleNamespace(**{**vars(args), key: value})
            self.assertIsNotNone(play_preflight.unsupported(changed, self.route))
        enabled.return_value = False
        self.assertIsNotNone(play_preflight.unsupported(args, self.route))
