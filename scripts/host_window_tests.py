"""CPU-only checks for fixture dispatch, PNG bytes, ownership refusal and cleanup."""
import ctypes
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import host_window_capture as capture
import host_window_owner as owner
import host_window_run as runner
import host_window_win32 as win
import host_window_check as check
import play_png
from host_window_help import contained


class HostWindowFixture(unittest.TestCase):
    def test_help_containment_rejects_grant4_and_supports_negative_monitor_origins(self):
        self.assertFalse(contained([217, -358, 2233, 1485], [0, 0, 2560, 1400]))
        self.assertTrue(contained([-1900, -200, -100, 900], [-1920, -200, 0, 1040]))
        self.assertFalse(contained([-1900, -201, -100, 900], [-1920, -200, 0, 1040]))
        self.assertFalse(contained([0, 0, 1920, 1080], [0, 0, 1920, 1040]))

    def test_status_is_complete_in_file_but_only_summary_reaches_stdout(self):
        import io
        import json
        import time
        from contextlib import redirect_stdout
        with tempfile.TemporaryDirectory(prefix='host-window-log-') as root:
            run = runner.Run.__new__(runner.Run)
            run.folder, run.started, run.events = Path(root), time.monotonic(), []
            reply = 'frame 42\nhelp true\nthread 7: latest_caller=0x12345\n'
            stdout = io.StringIO()
            with redirect_stdout(stdout):
                run.log('pipe', command='status', reply=reply)
            event = json.loads((run.folder / 'events.jsonl').read_text(encoding='utf-8'))
            self.assertEqual(event['reply'], reply)
            self.assertEqual(run.events[0], event)
            summary = json.loads(stdout.getvalue())
            self.assertEqual(summary['status'], {'frame': '42', 'help': 'true'})
            self.assertNotIn('thread 7', stdout.getvalue())
            self.assertEqual(summary['reply_bytes'], len(reply.encode('utf-8')))

    def test_busy_preflight_creates_report_without_launch_or_input(self):
        import json
        from contextlib import ExitStack
        from unittest.mock import Mock
        with tempfile.TemporaryDirectory(prefix='host-window-preflight-') as temporary:
            root = Path(temporary).resolve()
            package = root / 'target/packages/fixture'
            package.mkdir(parents=True)
            legacy = package.parent / 'psxrs.ini'
            legacy.write_text('[window]\nfullscreen=false\n', encoding='utf-8')
            folder = root / 'build/owned'
            job = Mock()
            with ExitStack() as stack:
                stack.enter_context(patch.object(check, 'ROOT', root))
                stack.enter_context(patch.object(check, 'PACKAGE', package))
                stack.enter_context(patch.object(check, 'sha', side_effect=lambda path:
                    check.HOST_HASH if path == check.EXE else check.IMAGE_HASH))
                stack.enter_context(patch.object(check, 'Job', return_value=job))
                stack.enter_context(patch.object(check.os, 'environ', {}))
                stack.enter_context(patch.object(
                    check.subprocess, 'check_output', return_value='{}'))
                spawned = stack.enter_context(patch.object(check.subprocess, 'Popen'))
                stack.enter_context(patch.object(
                    check.play_gpu, 'family', return_value={999: (0, '')}))
                availability = stack.enter_context(patch.object(
                    check.play_gpu, 'start_check', return_value='busy foreign PID999'))
                stack.enter_context(patch.object(check.user, 'SetProcessDpiAwarenessContext'))
                stack.enter_context(patch('sys.argv', ['fixture', '--grant', check.GRANT,
                                                       '--output', str(folder)]))
                self.assertEqual(check.main(), 1)
                spawned.assert_not_called()
                availability.assert_called_once()
            job.attach.assert_not_called()
            job.close.assert_called_once()
            result = json.loads((folder / 'result.json').read_text(encoding='utf-8'))
            self.assertIn('busy foreign PID999', result['error'])
            self.assertEqual(result['remaining_owned_pids'], [])
            self.assertNotIn('pid', result)
            self.assertTrue(result['legacy_unchanged'])

    def test_win32_layouts_and_explicit_repeat_bits(self):
        self.assertEqual(ctypes.sizeof(capture.Header), 40)
        self.assertEqual(ctypes.sizeof(owner.Limits), 64)
        self.assertEqual(ctypes.sizeof(owner.Extended), 144)
        self.assertEqual(ctypes.sizeof(win.GuiThread), 72)
        calls = []
        with patch.object(win, 'post', side_effect=lambda *args: calls.append(args)):
            win.key(111, 222, 0x70, repeats=3)
            win.key(111, 222, 0x0d, system=True)
        self.assertEqual(calls[0], (111, 222, win.WM_KEYDOWN, 0x70, 1))
        self.assertTrue(all(call[-1] & win.REPEAT for call in calls[1:4]))
        self.assertEqual(calls[4][2], win.WM_KEYUP)
        self.assertEqual(calls[5][-1], 1 | win.ALT_CONTEXT)
        self.assertTrue(calls[6][-1] & win.KEY_UP)

    def test_native_focus_requires_both_owned_thread_focus_and_foreground(self):
        def thread_info(thread, pointer):
            self.assertEqual(thread, 7)
            ctypes.cast(pointer, ctypes.POINTER(win.GuiThread)).contents.focus = 111
            return True
        with patch.object(win, 'owned') as ownership, \
                patch.object(win.user, 'GetWindowThreadProcessId', return_value=7), \
                patch.object(win.user, 'GetGUIThreadInfo', side_effect=thread_info), \
                patch.object(win.user, 'GetForegroundWindow', side_effect=[111, 333]):
            self.assertTrue(win.native_focus(111, 222))
            self.assertFalse(win.native_focus(111, 222))
            self.assertEqual(ownership.call_count, 2)

    def test_foreign_window_is_never_posted_to(self):
        with patch.object(win, 'owned', side_effect=RuntimeError('foreign')), \
                patch.object(win.user, 'PostMessageW') as posted:
            with self.assertRaises(RuntimeError):
                win.post(111, 222, win.WM_CLOSE)
            posted.assert_not_called()

    def test_capture_encoder_preserves_pixels_without_screen_access(self):
        with tempfile.TemporaryDirectory(prefix='host-window-png-') as root:
            path = Path(root) / 'fixture.png'
            path.write_bytes(capture.png(2, 1, bytes([0, 0, 255, 0, 0, 255, 0, 0])))
            width, height, channels, rows = play_png.decode(path)
            self.assertEqual((width, height, channels), (2, 1, 4))
            self.assertEqual(rows, [bytes([255, 0, 0, 255, 0, 255, 0, 255])])

    def test_faults_include_surface_loss_and_validation(self):
        for text in ['VUID-vkQueueSubmit-00067', 'VK_ERROR_DEVICE_LOST',
                     'Vulkan surface capability query failed with VkResult -1000000000',
                     'psxrs-build: failed import']:
            self.assertIsNotNone(runner.FAULT.search(text))
        self.assertIsNone(runner.FAULT.search('graphics: NVIDIA at PCI bus 04, device 00'))

    def test_close_uses_only_its_process_handle_on_timeout(self):
        from unittest.mock import Mock
        run = runner.Run.__new__(runner.Run)
        run.process = Mock(pid=222)
        run.process.wait.side_effect = [TimeoutError('blocked'), 0]
        run.process.poll.return_value = None
        run.close_lock = __import__('threading').Lock()
        run.closing, run.forced = False, False
        run.log = Mock()
        with patch.object(runner, 'windows', return_value={win.MAIN_CLASS: 111}), \
                patch.object(runner, 'post') as posted:
            run.close()
            posted.assert_called_once_with(111, 222, win.WM_CLOSE)
        run.process.kill.assert_called_once_with()
        self.assertTrue(run.forced)


if __name__ == '__main__':
    unittest.main()
