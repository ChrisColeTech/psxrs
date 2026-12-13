"""Source-probe decisions with a synthetic operator and guarded pipe."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch

import play
import play_lift_run
import play_scout
import play_steps
from play_watch import Stop


class Aim(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.enterContext(patch('play_lift_run.Load'))
        scenario = play.load_scenarios()['fl60-source-probe']
        run = self.run = play_lift_run.QuietRun(
            Path(folder.name), Mock(pid=42), play_steps.expand(scenario['steps']),
            360, scenario, None)
        self.addCleanup(run.events.close)
        run.process.poll.return_value = None
        run.guard = Mock()
        self.clock = 0
        run.now = lambda: self.clock
        run.wait = lambda delay: setattr(self, 'clock', self.clock + delay)
        run.check = Mock()
        run.status = Mock(return_value={'effective_input': play_scout.NEUTRAL})
        self.shots, self.proofs, self.responses = [], [], []

        def capture(name):
            self.shots.append((name, self.clock))
            return Path(f'{len(self.shots)}-{name}.png')

        def operator(message):
            proof = message.split('append exactly: ack ')[1]
            self.proofs.append(proof)
            reply = self.responses.pop(0) if self.responses else 'ack'
            line = 'ack ' + proof if reply == 'ack' else f'aim {proof} {reply}'
            if reply == 'stale':
                line = 'aim ' + self.proofs[-2] + ' RLeft~0.08'
            with run.commands.open('a', encoding='utf-8') as stream:
                stream.write(line + '\n')

        run.capture = capture
        run.say = operator
        self.pipe = self.enterContext(patch('play_control.pipe'))
        play_scout.checkpoint(run, 'Continue')
        play_scout.checkpoint(run, 'pier')

    def test_fresh_images_then_prompt_and_circle(self):
        self.responses = ['RLeft~0.08', 'RUp~0.12', 'RRight~0.12', 'RDown~0.08']
        self.pipe.side_effect = [
            'pressed right stick x 0', 'released right stick x',
            'pressed right stick y 0', 'released right stick y',
            'pressed right stick x 255', 'released right stick x',
            'pressed right stick y 255', 'released right stick y']
        play_scout.checkpoint(self.run, 'move')
        play_scout.checkpoint(self.run, 'Circle')
        self.assertEqual(len(self.run.confirmed), 4)
        self.assertEqual(len({proof.split()[-1] for proof in self.proofs}), 8)
        self.assertEqual([t for name, t in self.shots if name == 'move'],
                         [i * (0.25 + play_scout.SETTLE) for i in range(5)])
        self.assertEqual(self.run.status.call_count, 8)
        self.assertFalse(self.run.pending)
        self.assertEqual([c.args[1] for c in self.pipe.call_args_list], [
            'press RLeft~0.08', 'release RLeft', 'press RUp~0.12', 'release RUp',
            'press RRight~0.12', 'release RRight', 'press RDown~0.08', 'release RDown'])

    def test_no_fifth_pulse(self):
        self.responses = ['RLeft~0.08'] * 5
        self.pipe.side_effect = ['pressed right stick x 0', 'released right stick x'] * 4
        with self.assertRaisesRegex(Stop, 'invalid'):
            play_scout.checkpoint(self.run, 'move')
        self.assertEqual(self.pipe.call_count, 8)
        self.assertEqual(len(self.run.confirmed), 2)

    def test_old_proof_cannot_drive_new_image(self):
        self.responses = ['RLeft~0.08', 'stale']
        self.pipe.side_effect = ['pressed right stick x 0', 'released right stick x']
        with self.assertRaisesRegex(Stop, 'invalid'):
            play_scout.checkpoint(self.run, 'move')
        self.assertEqual(self.pipe.call_count, 2)

    def test_invalid_and_queued_decisions(self):
        history = self.run.checkpoint_history
        for bad in ('LUp~0.08', 'RUp~0.1', 'RLeft+RUp~0.08', 'RLeft~0.08\npress Cross'):
            self.run.commands.write_text(history, encoding='utf-8')
            self.responses = [bad]
            with self.assertRaisesRegex(Stop, 'invalid'):
                play_scout.checkpoint(self.run, 'move')
        self.pipe.assert_not_called()

    def test_scope_and_reserve(self):
        run = self.run
        for run.source_probe, run.guard in [(False, Mock()), (True, None)]:
            run.commands.write_text(run.checkpoint_history, encoding='utf-8')
            self.responses = ['RUp~0.08']
            with self.assertRaisesRegex(Stop, 'invalid'):
                play_scout.checkpoint(run, 'move')
        run.guard = Mock()
        self.clock = run.limit - play_scout.ROUTE_RESERVE - 1
        run.commands.write_text(run.checkpoint_history, encoding='utf-8')
        self.responses = ['RUp~0.08']
        with self.assertRaisesRegex(Stop, 'insufficient'):
            play_scout.checkpoint(run, 'move')
        run.commands.write_text(run.checkpoint_history, encoding='utf-8')
        self.clock = 0
        play_scout.checkpoint(run, 'move')
        self.responses = ['RUp~0.08']
        with self.assertRaisesRegex(Stop, 'invalid'):
            play_scout.checkpoint(run, 'Circle')
        self.pipe.assert_not_called()

    def test_failed_press_still_releases_and_refusal_stops(self):
        self.responses = ['RUp~0.12']
        self.pipe.side_effect = [TimeoutError(), 'error: refused']
        with self.assertRaisesRegex(Stop, 'release failed'):
            play_scout.checkpoint(self.run, 'move')
        self.assertIn('RUp', self.run.pending)
        self.assertEqual(len(self.shots), 3)

    def test_neutral_is_required_before_recapture(self):
        self.responses = ['RUp~0.12']
        self.pipe.side_effect = ['pressed right stick y 0', 'released right stick y']
        self.run.status.side_effect = [{'effective_input': play_scout.NEUTRAL}, {}]
        with self.assertRaisesRegex(Stop, 'neutral'):
            play_scout.checkpoint(self.run, 'move')
        self.assertEqual(len(self.shots), 3)
