"""Windows lift safety latch, no GPU, real process or pipe."""
import os
import tempfile
import threading
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import play_lift
import play_lift_run
import play_report
import play_result
import play_supervise
import quiet_play
from play_watch import Stop


class Safety(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.output = self.folder / 'player.out.txt'
        self.output.touch()
        process = Mock(pid=42)
        process.poll.return_value = None
        with patch('play_lift_run.Load'):
            self.run = play_lift_run.QuietRun(self.folder, process, [], 60, {}, None)
        self.addCleanup(self.run.events.close)
        self.pipe = self.enterContext(patch('play_control.pipe', return_value='quitting'))
        self.guard = self.run.guard = play_supervise.Guard(self.run)

    def test_first_missing_status_quits_before_another_step(self):
        self.pipe.side_effect = [TimeoutError('miss'), 'quitting']
        with self.assertRaisesRegex(Stop, 'status'):
            self.run.control('status')
        with self.assertRaises(Stop):
            self.run.control('press Cross')
        self.assertEqual([c.args[:2] for c in self.pipe.call_args_list],
                         [(42, 'status'), (42, 'quit')])

    def test_startup_status_is_not_retried(self):
        self.pipe.side_effect = [TimeoutError('miss'), 'quitting']
        with self.assertRaisesRegex(Stop, 'status'):
            quiet_play.check_start(quiet_play.Player(self.run.process), 'game', None,
                                   guard=self.guard)
        self.assertEqual([c.args[1] for c in self.pipe.call_args_list], ['status', 'quit'])

    def test_busy_capture_is_not_retried(self):
        self.pipe.side_effect = ['error: no retained game frame', 'quitting']
        with self.assertRaisesRegex(Stop, 'failed command'):
            self.run.capture('test')
        self.assertEqual(self.pipe.call_count, 2)
        self.assertEqual(self.pipe.call_args.args[:2], (42, 'quit'))

    def test_splash_and_fresh_presents_advance_deadline(self):
        self.guard.status('frame 0', 0)
        for now in (1, 4, 7):
            self.guard.status(f'frame {now}\naccepted_presents {now}', now)
            self.guard.check(now)
        self.pipe.assert_not_called()

    def test_stale_present_even_if_frame_counter_moves(self):
        self.guard.status('frame 1\naccepted_presents 1', 1)
        self.guard.status('frame 2\naccepted_presents 1', 3)
        self.guard.check(1 + play_supervise.STALL)
        self.assertIn('progress', self.guard.reason)
        self.assertEqual(self.pipe.call_count, 1)

    def test_no_progress_during_blocked_capture(self):
        self.guard.until = 0
        called = threading.Event()
        self.pipe.side_effect = lambda *args: called.set() or 'quitting'
        self.guard.start()
        try:
            self.assertTrue(called.wait(2))
        finally:
            self.guard.finish()
        self.assertEqual(self.pipe.call_args.args[:2], (42, 'quit'))

    def test_loss_goes_directly_to_quit_even_before_first_frame(self):
        self.output.write_bytes(b'lift progress graphics: VK_ERROR_DEVICE_LOST')
        self.guard.check(0)
        self.assertIn('VK_ERROR', self.guard.reason)
        self.assertEqual(self.pipe.call_count, 1)

    def test_never_contact_an_exited_process(self):
        self.run.process.poll.return_value = 1
        self.guard.check(1000)
        self.pipe.assert_not_called()

    def test_totals_are_not_sample_counts_and_do_not_clear_faults(self):
        self.output.write_text('lift image: mutex relock sequence (F6): thread 7 count 32\n'
                               'lift image: mutex unlock refused 80020001 by the image (F6)\n'
                               'lift image: F6 totals: paired 71 unpaired 1 '
                               '(EDEADLK, release 0, EPERM; unpaired EPERM)\n')
        self.assertIn('paired 71 unpaired 1', play_report.relocks(self.folder)[-1])
        self.assertEqual(len(play_result.runtime_faults(self.folder)), 1)

    def test_windows_only_and_not_in_player_environment(self):
        with patch.dict(os.environ, {'PSXRS_FL60_SUPERVISE': '1'}, clear=True):
            with patch('play_supervise.WINDOWS', True):
                self.assertTrue(play_supervise.enabled())
                self.assertEqual(play_lift.environment({}, []), {})
            with patch('play_supervise.WINDOWS', False):
                self.assertFalse(play_supervise.enabled())
                with self.assertRaises(SystemExit):
                    play_lift.environment({}, [])
