"""Blocked peers and clock fixtures; never contacts a game/window/device."""
import io
import os
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

import play_control
import play_deadline
import play_lift
import play_lift_run
import play_result
import play_screens


class BlockingStream:
    def __init__(self):
        self.cancelled = threading.Event()
        self.closed = False
        self.sent = []

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.closed = True

    def write(self, data):
        self.sent.append(data)

    def read(self, size):
        self.cancelled.wait(5)
        raise OSError('cancelled read')


class Deadlines(unittest.TestCase):
    @unittest.skipUnless(os.name == 'nt', 'Windows synchronous pipe cancellation')
    def test_actual_cancel_of_owned_fake_pipe_without_server_disconnect(self):
        import _winapi
        ready, connected, release = (threading.Event() for _ in range(3))
        errors = []
        def server():
            handle = None
            try:
                handle = _winapi.CreateNamedPipe(r'\\.\pipe\psxrs_ctl_%d' % os.getpid(),
                    _winapi.PIPE_ACCESS_DUPLEX, _winapi.PIPE_WAIT,
                    _winapi.PIPE_UNLIMITED_INSTANCES, 4096, 4096, 0, 0)
                ready.set()
                try:
                    _winapi.ConnectNamedPipe(handle, overlapped=False)
                except OSError as error:
                    if error.winerror != 535:  # Client connected before ConnectNamedPipe.
                        raise
                _winapi.ReadFile(handle, 4096)
                connected.set()
                release.wait(5)  # Deliberately never sends a response.
            except OSError as error:
                errors.append(error)
            finally:
                if handle is not None:
                    _winapi.CloseHandle(handle)
        worker = threading.Thread(target=server, daemon=True)
        worker.start()
        try:
            self.assertTrue(ready.wait(1))
            with self.assertRaisesRegex(TimeoutError, 'worker cancelled'):
                play_control.pipe(os.getpid(), 'status', .1)
            self.assertTrue(connected.is_set())
            self.assertTrue(worker.is_alive(), 'peer must still be blocked during cancellation')
        finally:
            release.set()
            worker.join(2)
        self.assertFalse(worker.is_alive())
        self.assertEqual(errors, [])

    def test_blocked_pipe_read_is_cancelled_joined_and_closed(self):
        stream = BlockingStream()
        start = time.monotonic()
        with mock.patch('builtins.open', return_value=stream), \
                mock.patch('play_control.read_chunk', side_effect=lambda stream, size:
                           stream.read(size)), \
                mock.patch('play_deadline.cancel_io', side_effect=lambda thread:
                           stream.cancelled.set()) as cancel:
            with self.assertRaisesRegex(TimeoutError, 'deadline'):
                play_control.pipe(123, 'status', .02)
        self.assertLess(time.monotonic() - start, 1)
        self.assertTrue(stream.closed)
        worker = cancel.call_args.args[0]
        self.assertFalse(worker.is_alive())

    def test_partial_reply_followed_by_read_error_is_not_accepted(self):
        stream = mock.MagicMock()
        stream.__enter__.return_value = stream
        stream.read.side_effect = [b'pressed Cross', OSError('broken')]
        with mock.patch('builtins.open', return_value=stream), \
                mock.patch('play_control.read_chunk', side_effect=lambda stream, size:
                           stream.read(size)):
            with self.assertRaisesRegex(OSError, 'incomplete control reply'):
                play_control.pipe(123, 'press Cross', 1)

    def test_failed_peer_kill_still_cancels_and_joins_io_worker(self):
        release = threading.Event()
        with mock.patch('play_deadline.cancel_io', side_effect=lambda thread: release.set()) as io:
            with self.assertRaisesRegex(TimeoutError, 'cancellation error: kill failed'):
                play_deadline.bounded(lambda: release.wait(5), .01,
                                      mock.Mock(side_effect=OSError('kill failed')))
        self.assertFalse(io.call_args.args[0].is_alive())

    def test_missing_pipe_open_has_total_bound(self):
        with mock.patch('builtins.open', side_effect=OSError('absent')):
            with self.assertRaises(TimeoutError):
                play_control.pipe(123, 'status', .02)

    def test_independent_deadline_kills_only_owned_handle_while_worker_blocked(self):
        process = mock.Mock()
        process.poll.return_value = None
        deadline = play_deadline.Deadline(process, .02, grace=.01)
        try:
            deadline.timer.join(1)
            self.assertFalse(deadline.timer.is_alive())
            process.kill.assert_called_once_with()
            self.assertTrue(deadline.forced)
        finally:
            deadline.close()

    def test_fake_clock_deadline_uses_spawn_time_not_first_status(self):
        process = mock.Mock()
        process.poll.return_value = 0
        with mock.patch('play_deadline.threading.Timer') as timer, \
                mock.patch('play_deadline.time.monotonic', return_value=105):
            deadline = play_deadline.Deadline(process, 10, started=100)
            self.assertEqual(deadline.remaining(), 5)
            self.assertEqual(timer.call_args.args[0], 7)
            deadline.expire()
            process.kill.assert_not_called()
            deadline.close()

    def test_missing_status_cannot_bypass_overall_limit(self):
        run = object.__new__(play_lift_run.QuietRun)
        run.limit, run.mute = 10, True
        run.now = mock.Mock(return_value=10)
        with mock.patch('quiet_play.foreground') as foreground:
            with self.assertRaisesRegex(play_lift_run.Stop, 'deadline with missing status'):
                run.check()
            foreground.assert_not_called()

    def test_blocked_matcher_read_kills_peer_and_bounds_close(self):
        blocked = threading.Event()
        process = mock.Mock()
        process.stdin = io.StringIO()
        process.stdout.readline.side_effect = lambda: blocked.wait(5) or ''
        process.kill.side_effect = blocked.set
        process.poll.return_value = None
        matcher = object.__new__(play_screens.Matcher)
        matcher.process, matcher.timeout = process, .02
        with self.assertRaises(TimeoutError):
            matcher.score(Path('fake.png'))
        matcher.close()
        self.assertTrue(blocked.is_set())
        process.wait.assert_called_with(2)

    def test_broken_matcher_start_closes_owned_peer(self):
        process = mock.Mock()
        process.stdin, process.stdout = io.StringIO(), io.StringIO('not ready\n')
        process.poll.return_value = None
        with mock.patch('play_screens.subprocess.Popen', return_value=process):
            with self.assertRaisesRegex(RuntimeError, 'did not start'):
                play_screens.Matcher({})
        process.kill.assert_called_once_with()
        self.assertTrue(process.stdout.closed)

    def test_report_timeout_kills_worker_and_waits_with_bound(self):
        process = mock.Mock(exitcode=None)
        process.is_alive.side_effect = [True, True, False]
        context = mock.Mock()
        context.Process.return_value = process
        with mock.patch('play_result.multiprocessing.get_context', return_value=context):
            with self.assertRaisesRegex(TimeoutError, 'report exceeded'):
                play_result.render(Path('fake'), timeout=.01)
        process.kill.assert_called_once_with()
        self.assertEqual(process.join.call_args_list[-1].args, (2,))

    def test_cleanup_continues_after_failed_release(self):
        run, process, matcher, deadline = (mock.Mock() for _ in range(4))
        run.watcher.is_alive.return_value = True
        run.watcher.found = None
        run.release_inputs.side_effect = OSError('release failed')
        attempted = []
        with mock.patch('play_lift.close', return_value='exited'):
            for label, action in play_lift.cleanup_actions(run, process, matcher, deadline):
                attempted.append(label)
                try:
                    action()
                except OSError:
                    pass
        self.assertEqual(attempted, ['input releases', 'watcher', 'player', 'matcher',
                                     'events', 'deadline'])
        matcher.close.assert_called_once_with()
        deadline.close.assert_called_once_with()


if __name__ == '__main__':
    unittest.main()
