"""Reply framing and a harness-owned Windows server matching front's flush/disconnect sequence."""
import ctypes
import errno
import os
import sys
import threading
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_control
import play_deadline

REPLY = 'backend lift\nframe 12\nfps 60\ntitle Tétris\n'


class Server:
    def __init__(self, chunks, pause=False):
        self.chunks, self.pause = chunks, pause
        self.ready, self.first, self.release = (threading.Event() for _ in range(3))
        self.errors, self.request = [], None
        self.thread = threading.Thread(target=self.serve, daemon=True)

    def serve(self):
        import _winapi
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        for name in ('FlushFileBuffers', 'DisconnectNamedPipe'):
            getattr(kernel, name).argtypes = [ctypes.c_void_p]
            getattr(kernel, name).restype = ctypes.c_int
        handle = None
        try:
            handle = _winapi.CreateNamedPipe(r'\\.\pipe\psxrs_ctl_%d' % os.getpid(),
                _winapi.PIPE_ACCESS_DUPLEX, _winapi.PIPE_WAIT,
                _winapi.PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, 0)
            self.ready.set()
            try:
                _winapi.ConnectNamedPipe(handle, overlapped=False)
            except OSError as error:
                if error.winerror != 535:
                    raise
            self.request = _winapi.ReadFile(handle, 4096)[0]
            for index, chunk in enumerate(self.chunks):
                if chunk:
                    count, _ = _winapi.WriteFile(handle, chunk)
                    if count != len(chunk):
                        raise AssertionError('fixture write was incomplete')
                if not kernel.FlushFileBuffers(handle):
                    raise ctypes.WinError(ctypes.get_last_error())
                if index == 0:
                    self.first.set()
                    if self.pause:
                        self.release.wait(3)
            if not kernel.DisconnectNamedPipe(handle):
                raise ctypes.WinError(ctypes.get_last_error())
        except BaseException as error:
            self.errors.append(error)
        finally:
            if handle is not None:
                _winapi.CloseHandle(handle)

    def __enter__(self):
        self.thread.start()
        if not self.ready.wait(2):
            raise AssertionError('fake pipe did not start: %r' % self.errors)
        return self

    def __exit__(self, *args):
        self.release.set()
        self.thread.join(2)
        if self.thread.is_alive():
            play_deadline.cancel_io(self.thread)
            self.thread.join(1)
        if self.thread.is_alive() or self.errors:
            raise AssertionError('fake server cleanup: %r' % self.errors)


@unittest.skipUnless(os.name == 'nt', 'Windows named-pipe server lifecycle')
class WindowsReply(unittest.TestCase):
    def test_real_multiline_reply_survives_flush_disconnect_close(self):
        with Server([REPLY.encode('utf-8')]) as server:
            self.assertEqual(play_control.pipe(os.getpid(), 'status', 2), REPLY)
        self.assertEqual(server.request, b'status\n')

    def test_first_newline_does_not_complete_multiline_reply(self):
        answers, done = [], threading.Event()
        def client():
            try:
                answers.append(play_control.pipe(os.getpid(), 'status', 2))
            except BaseException as error:
                answers.append(error)
            finally:
                done.set()
        with Server([b'backend lift\n', b'frame 12\nfps 60\n'], pause=True) as server:
            worker = threading.Thread(target=client, daemon=True)
            worker.start()
            try:
                self.assertTrue(server.first.wait(1))
                self.assertFalse(done.wait(.05), 'client returned before server disconnect')
            finally:
                server.release.set()
                worker.join(3)
            self.assertFalse(worker.is_alive())
            self.assertEqual(answers, ['backend lift\nframe 12\nfps 60\n'])

    def test_real_empty_partial_and_invalid_utf8_are_rejected(self):
        for reply in (b'', b'\n', b'frame 12', b'backend lift\nframe ', b'title \xff\n'):
            with self.subTest(reply=reply), Server([reply]):
                with self.assertRaises(OSError):
                    play_control.pipe(os.getpid(), 'status', 2)


class ReplyFraming(unittest.TestCase):
    def read(self, chunks):
        stream = mock.MagicMock()
        stream.__enter__.return_value = stream
        stream.read.side_effect = chunks
        with mock.patch('play_control._connect', return_value=stream), \
                mock.patch('play_control.read_chunk', side_effect=lambda stream, size:
                           stream.read(size)):
            return play_control.pipe(123, 'status', 1)

    def error(self, code):
        error = OSError(22, 'original transport error')
        error.winerror = code
        return error

    def test_eof_and_only_documented_disconnect_errors_accept_complete_reply(self):
        for ending in (b'', self.error(109), self.error(233)):
            with self.subTest(ending=ending):
                self.assertEqual(self.read([REPLY.encode('utf-8'), ending]), REPLY)

    def test_empty_partial_and_invalid_utf8_fail_at_every_allowed_ending(self):
        for ending in (b'', self.error(109), self.error(233)):
            for reply in (b'', b'\n', b' \r\n', b'frame 12', b'frame 12\nfps ', b'\xff\n'):
                with self.subTest(reply=reply, ending=ending), self.assertRaises(OSError):
                    self.read([reply, ending] if reply else [ending])

    def test_unexpected_errors_preserve_code_cause_and_command_context(self):
        for code in (5, 6, 234, 995, None):
            error = self.error(code)
            with self.subTest(code=code), self.assertRaises(OSError) as failed:
                self.read([REPLY.encode(), error])
            self.assertEqual(failed.exception.errno, error.errno)
            self.assertEqual(getattr(failed.exception, 'winerror', None), code)
            self.assertIs(failed.exception.__cause__, error)
            self.assertIn('status', str(failed.exception))
            self.assertIn('original transport error', str(failed.exception))

    def test_truncated_disconnect_retains_original_native_error(self):
        error = self.error(233)
        with self.assertRaises(OSError) as failed:
            self.read([b'backend lift\nframe ', error])
        self.assertEqual(failed.exception.winerror, 233)
        self.assertIs(failed.exception.__cause__, error)

    def test_native_timeout_error_is_not_replaced_by_harness_timeout(self):
        error = TimeoutError(errno.ETIMEDOUT, 'original native timeout')
        error.winerror = 1460
        with self.assertRaises(OSError) as failed:
            self.read([REPLY.encode(), error])
        self.assertEqual(failed.exception.errno, error.errno)
        self.assertEqual(failed.exception.winerror, 1460)
        self.assertIs(failed.exception.__cause__, error)

    def test_utf8_may_span_chunks_and_reply_waits_for_disconnect(self):
        raw = REPLY.encode('utf-8')
        split = raw.index(b'\xc3') + 1
        self.assertEqual(self.read([raw[:split], raw[split:], self.error(233)]), REPLY)

    def test_maximum_size_is_still_enforced(self):
        with self.assertRaisesRegex(OSError, '1 MiB'):
            self.read([b'a' * 1048576, b'\n', b''])

    def test_cancellation_after_complete_line_is_not_success(self):
        cancelled = threading.Event()
        stream = mock.MagicMock()
        stream.__enter__.return_value = stream
        def read(size):
            cancelled.set()
            return b'backend lift\n'
        stream.read.side_effect = read
        with mock.patch('play_control._connect', return_value=stream), \
                mock.patch('play_control.read_chunk', side_effect=lambda stream, size:
                           stream.read(size)):
            with self.assertRaises(TimeoutError):
                play_control.exchange(123, 'status', 1, cancelled)


if __name__ == '__main__':
    unittest.main()
