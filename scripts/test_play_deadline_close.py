"""Owned CPU-only children and deterministic deadline/cleanup interleavings."""
import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

import play_deadline
import play_lift
import play_result
import play_shell
import test_play_lifecycle


class DeadlineClose(unittest.TestCase):
    def result(self, deadline):
        result = dict(cleanup_errors=[])
        play_deadline.record_exit(result, deadline.process, deadline)
        return json.loads(json.dumps(result))

    def child(self):
        child = subprocess.Popen([sys.executable, '-B', '-c', 'import sys; sys.stdin.read()'],
                                 stdin=subprocess.PIPE)
        self.addCleanup(child.wait, 3)
        self.addCleanup(child.stdin.close)
        return child

    def test_live_poll_then_natural_zero_before_kill_still_fails_lift(self):
        # Fire during the quit wait. Only after the timer sees live does another
        # waiter collect the natural exit, so Popen.kill can return without acting.
        child = self.child()
        fixture = test_play_lifecycle.Lifecycle()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        fixture.presses = {'press Cross': 'pressed Cross', 'press Square': 'pressed Square'}
        process = fixture.process
        process.poll.side_effect = child.poll

        def race():
            child.stdin.close()
            self.assertEqual(child.wait(3), 0)
            child.kill()

        process.kill.side_effect = race
        with mock.patch('play_deadline.threading.Timer') as timer:
            timer.return_value.is_alive.return_value = False
            process.wait.side_effect = lambda timeout: timer.call_args.args[1]()
            result = fixture.run_fixture()
        self.assertEqual(result['closed'], 'quit (quitting), exit code 0')
        process.kill.assert_called_once_with()
        self.assertFalse(result['success'])
        self.assertEqual(play_result.exit_code(fixture.folder), 1)
        self.assertIn('kill attempted', result['cleanup_errors'][0])
        self.assertNotIn('ended the player', str(result))
        details = result['deadline']
        self.assertEqual(details['timer_poll'], 'live')
        self.assertLessEqual(details['timer_fired_s'], details['attempts'][0]['at_s'])
        self.assertEqual(details['attempts'][0]['source'], 'timer')
        self.assertEqual(details['attempts'][0]['state'], 'returned')
        self.assertEqual(result['exit_code'], 0)

    def test_timer_observes_natural_exit_no_attempt_or_failure(self):
        child = self.child()
        child.stdin.close()
        self.assertEqual(child.wait(3), 0)
        with mock.patch.object(child, 'kill') as kill:
            deadline = play_deadline.Deadline(child, 0, grace=0)
            deadline.timer.join(2)
            deadline.close()
            kill.assert_not_called()
        result = self.result(deadline)
        self.assertEqual(result['cleanup_errors'], [])
        self.assertEqual(result['deadline']['timer_poll'], 'exit 0')
        self.assertEqual(result['deadline']['attempts'], [])

    def test_timer_stops_real_owned_child_while_release_is_blocked(self):
        child = self.child()
        run = mock.Mock(watcher=None)
        run.events.close.return_value = None

        def release():
            child.wait(3)
            return []

        run.release_inputs.side_effect = release
        deadline = play_deadline.Deadline(child, .1, grace=.01)
        errors = []
        closed = play_lift.clean_up(run, child, deadline, errors)
        self.assertEqual(errors, [])
        self.assertTrue(closed.startswith('exited (code '))
        result = self.result(deadline)
        self.assertNotIn(result['exit_code'], (None, 0))
        self.assertIn('kill attempted', result['cleanup_errors'][0])
        self.assertEqual(result['deadline']['attempts'][0]['source'], 'timer')
        self.assertFalse(deadline.timer.is_alive())

    def test_delayed_exit_observation_does_not_issue_a_second_kill(self):
        process = mock.Mock()
        process.poll.return_value = None
        process.wait.return_value = 1
        deadline = play_deadline.Deadline(process, 60)
        deadline.expire()
        deadline.close()
        process.kill.assert_called_once_with()
        process.wait.assert_called_once_with(2)

    def test_blocked_timer_call_times_out_without_locking_cleanup_or_reissuing(self):
        entered, release = threading.Event(), threading.Event()
        process = mock.Mock()
        process.poll.return_value = None
        process.wait.side_effect = subprocess.TimeoutExpired('fixture', 2)

        def blocked():
            entered.set()
            release.wait(4)

        process.kill.side_effect = blocked
        deadline = play_deadline.Deadline(process, 0, grace=0)
        try:
            self.assertTrue(entered.wait(2))
            with mock.patch('play_deadline.IO_GRACE', .01):
                deadline.close()
            self.assertTrue(deadline.timer.is_alive())
            process.kill.assert_called_once_with()
            process.wait.assert_called_once_with(2)
            result = self.result(deadline)
        finally:
            release.set()
            deadline.timer.join(2)
        self.assertFalse(deadline.timer.is_alive())
        self.assertEqual(result['deadline']['attempts'][0]['state'], 'pending')
        self.assertIn('no exit observed', result['cleanup_errors'][0])
        self.assertIn('timer still active', str(result['cleanup_errors']))
        self.assertIn('TimeoutExpired', str(result['cleanup_errors']))

    def test_explicit_kill_error_allows_close_fallback_and_remains_failed(self):
        process = mock.Mock()
        process.poll.return_value = None
        process.kill.side_effect = [PermissionError('denied'), None]
        process.wait.side_effect = lambda timeout: setattr(process.poll, 'return_value', 0)
        deadline = play_deadline.Deadline(process, 60)
        deadline.expire()
        deadline.close()
        result = self.result(deadline)
        self.assertEqual(result['exit_code'], 0)
        self.assertEqual([(a['source'], a['state']) for a in result['deadline']['attempts']],
                         [('timer', 'error'), ('close', 'returned')])
        self.assertIn('PermissionError: denied', str(result['cleanup_errors']))

    def test_cancelled_timer_with_live_child_is_a_close_attempt_not_timer_expiry(self):
        process = mock.Mock()
        process.poll.return_value = None
        process.wait.side_effect = lambda timeout: setattr(process.poll, 'return_value', 0)
        deadline = play_deadline.Deadline(process, 60)
        deadline.close()
        result = self.result(deadline)
        self.assertIsNone(result['deadline']['timer_fired_s'])
        self.assertIn('kill attempted (close', result['cleanup_errors'][0])
        self.assertFalse(deadline.timer.is_alive())

    def test_cancel_and_final_poll_failures_are_bounded_and_visible(self):
        process = mock.Mock()
        process.poll.side_effect = [0, OSError('lost handle')]
        with mock.patch('play_deadline.threading.Timer') as timer:
            timer.return_value.cancel.side_effect = RuntimeError('cancel ' + 'x' * 1000)
            timer.return_value.is_alive.return_value = False
            deadline = play_deadline.Deadline(process, 60)
            deadline.close()
            timer.return_value.join.assert_called_once_with(play_deadline.IO_GRACE)
        result = self.result(deadline)
        self.assertIsNone(result['exit_code'])
        self.assertIn('lost handle', str(result['cleanup_errors']))
        self.assertIn('RuntimeError: cancel', str(result['cleanup_errors']))
        self.assertLess(len(str(result['cleanup_errors'])), 500)
        process.kill.assert_not_called()

    @unittest.skipUnless(os.name == 'nt', 'Windows kill and terminate are the same operation')
    def test_quit_timeout_and_timer_share_one_windows_attempt(self):
        process = mock.Mock()
        process.poll.return_value = None
        deadline = play_deadline.Deadline(process, 60)

        def wait(timeout):
            if process.wait.call_count == 1:
                deadline.expire()
                raise subprocess.TimeoutExpired('fixture', timeout)
            process.poll.return_value = 0

        process.wait.side_effect = wait
        with mock.patch('play_control.pipe', return_value='quitting'):
            closed = play_lift.close(process, deadline=deadline)
        deadline.close()
        process.kill.assert_called_once_with()
        process.terminate.assert_not_called()
        self.assertIn('did not exit', closed)
        self.assertIn('observed exit code 0', self.result(deadline)['cleanup_errors'][0])

    def test_shell_cleanup_observes_exit_without_a_lift_game_folder(self):
        process = mock.Mock(pid=45)
        process.poll.return_value = None
        process.wait.side_effect = lambda timeout: setattr(process.poll, 'return_value', 0)
        with tempfile.TemporaryDirectory() as root, \
                mock.patch('play_shell.subprocess.Popen', return_value=process), \
                mock.patch('play_steps.Run.execute', return_value=None), \
                mock.patch('play_control.pipe', return_value='quitting') as pipe, \
                mock.patch('play_result.finish') as finish:
            folder = Path(root) / 'run'
            play_shell.start(mock.Mock(env=[], seconds=10), dict(steps=[]),
                             'fixture', 'source', 'shell', folder, root)
            result = finish.call_args.args[1]
        pipe.assert_called_once_with(45, 'quit', 5.0, None)
        self.assertEqual(result['cleanup_errors'], [])
        self.assertEqual(result['exit_code'], 0)
        self.assertIsNone(result['deadline']['timer_fired_s'])
        process.kill.assert_not_called()
