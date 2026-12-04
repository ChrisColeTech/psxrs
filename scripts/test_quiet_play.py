"""quiet_play.py against a pretend player: a process of its own that answers on the real control
pipe. It has no window, reads no input and starts nothing."""
import argparse
import contextlib
import io
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_control  # noqa: E402
import quiet_gpu  # noqa: E402
import quiet_play  # noqa: E402


def host(folder, audio, used_after, ignore_quit, quits_after=10**9):
    """Answers the pipe until `quit`. From status `used_after` on, the window has been used.
    After `quits_after` statuses it quits as if somebody else had sent `quit`: it stops
    answering, and exits a moment later."""
    import _winapi
    import os
    name = r'\\.\pipe\psxrs_ctl_%d' % os.getpid()
    count, deadline = 0, time.monotonic() + 30
    while time.monotonic() < deadline:
        if count >= quits_after:
            time.sleep(1.5)
            return
        pipe = _winapi.CreateNamedPipe(name, _winapi.PIPE_ACCESS_DUPLEX, _winapi.PIPE_WAIT,
                                       _winapi.PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, 0)
        with contextlib.suppress(OSError):
            _winapi.ConnectNamedPipe(pipe, overlapped=False)
        line = _winapi.ReadFile(pipe, 4096)[0].decode().strip()
        print(line, flush=True)
        reply = 'ok\n'
        if line == 'status':
            count += 1
            used = int(count >= used_after)
            reply = 'focused 0\ntest_run %s\ntest_run_used %d\ntest_run_audio %s\n' % (
                folder, used, audio)
        _winapi.WriteFile(pipe, reply.encode())
        _winapi.CloseHandle(pipe)
        if line == 'quit' and not ignore_quit:
            return


class QuietPlay(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.pids = []

    def play(self, audio='silent', used_after=10**9, ignore_quit=False, seconds=1.5, folder=None,
             quits_after=10**9):
        wanted = str(self.root / 'run')
        arguments = argparse.Namespace(exe='', package='', folder=wanted, seconds=seconds,
                                       every=0.5, at=[('0.2', 'press Cross~0.1')])
        shown = folder or wanted
        command = [sys.executable, __file__, 'host', shown, audio, str(used_after),
                   str(int(ignore_quit)), str(quits_after)]
        started = subprocess.Popen

        def start(*values, **options):
            self.assertEqual(options['creationflags'], quiet_play.FLAGS)
            process = started(*values, **options)
            self.pids.append(process.pid)
            self.process = process
            return process
        text = io.StringIO()
        with mock.patch.object(quiet_play, 'command', lambda _: command), \
                mock.patch.object(quiet_play, 'foreground', lambda: (1, 1)), \
                mock.patch.object(subprocess, 'Popen', start), \
                contextlib.redirect_stdout(text):
            code = quiet_play.play(arguments)
        output = next(self.root.glob('run-*.out.txt')).read_text()
        return code, text.getvalue(), output.split('\n')

    def test_an_unused_run_is_driven_and_closed(self):
        code, text, commands = self.play()
        self.assertEqual(code, 0, text)
        self.assertIsNotNone(self.process.poll())
        self.assertEqual(commands[0], 'status')
        self.assertIn('press Cross~0.1', commands)
        self.assertIn(r'capture captures\001.png', commands)
        self.assertIn('quit', commands)

    def test_a_used_window_is_only_logged_and_the_run_goes_on(self):
        """Window use never stops a run (lead, 2026-12-04): it is driven to its limit and
        closed, and the use is told once."""
        code, text, commands = self.play(used_after=3)
        self.assertEqual(code, 0, text)
        self.assertIn('window used 1, focused 0 (information only)', text)
        self.assertEqual(text.count('window used 1'), 1)
        self.assertIn(r'capture captures\002.png', commands)
        self.assertEqual(commands[-2:], ['quit', ''])
        self.assertIsNotNone(self.process.poll(), 'closed: nobody can be playing a test run')

    def test_a_focused_window_at_start_does_not_stop_the_run(self):
        """Since the nxrs window port the window may hold focus at launch: lane 1's runs
        stopped at 0.5 s three times in a row."""
        said = []
        status = {'test_run': 'D:\\r', 'test_run_audio': 'silent', 'test_run_used': '0',
                  'focused': '1'}
        player = mock.Mock(running=lambda: True, pid=1)
        with mock.patch.object(quiet_play, 'fields', lambda pid, timeout=5.0: status), \
                mock.patch.object(quiet_play, 'foreground', lambda: (2, 1)):
            self.assertIsNone(quiet_play.check_start(player, 'D:\\r', (1, 1), said.append))
        self.assertEqual(said, ['the foreground window changed while the player started '
                                '(information only)',
                                'window used 0, focused 1 (information only)'])

    def test_a_player_that_quits_while_it_is_driven_is_said_to_have_ended(self):
        # Statuses wait only briefly, so the player is still exiting when one goes unanswered.
        answered = quiet_play.fields
        with mock.patch.object(quiet_play, 'fields', lambda pid, timeout=5.0: answered(pid, 0.3)):
            code, text, commands = self.play(quits_after=3, seconds=20)
        self.assertEqual(code, 1, text)
        self.assertIn('STOPPED: the player ended with exit code 0', text)
        self.assertNotIn('LEFT RUNNING', text)
        self.assertNotIn('quit', commands, 'it sent no quit of its own')

    def test_closing_a_player_that_is_quitting_says_that_it_exited(self):
        command = [sys.executable, __file__, 'host', str(self.root), 'silent', '1000', '0', '0']
        process = subprocess.Popen(command, stdout=subprocess.DEVNULL)
        self.addCleanup(process.wait, 10)
        player, answered, text = quiet_play.Player(process), quiet_play.fields, io.StringIO()
        with mock.patch.object(quiet_play, 'fields', lambda pid, timeout=5.0: answered(pid, 0.3)), \
                contextlib.redirect_stdout(text):
            self.assertTrue(player.close())
        self.assertIn('player %d exited with code 0' % process.pid, text.getvalue())

    def test_a_player_that_ignores_quit_is_ended_by_its_handle(self):
        with mock.patch.object(quiet_play, 'QUIT_LIMIT', 1.0):
            code, text, _ = self.play(ignore_quit=True, seconds=0.5)
        self.assertEqual(code, 0)
        self.assertIn('ignored quit', text)
        self.assertIsNotNone(self.process.poll())

    def test_a_run_with_sound_or_in_another_folder_goes_no_further(self):
        for options in (dict(audio='on'), dict(folder='C:\\other')):
            with self.subTest(options):
                for old in self.root.glob('run-*.out.txt'):
                    old.unlink()
                code, text, commands = self.play(**options)
                self.assertEqual(code, 1)
                self.assertIn('STOPPED: the test run is', text)
                self.assertNotIn('press Cross~0.1', commands)
                self.assertIsNotNone(self.process.poll(), 'unused, so it was closed')

    def test_the_help_for_at_names_sticks_triggers_and_release(self):
        text = io.StringIO()
        with mock.patch.object(sys, 'argv', ['quiet_play.py', '--help']), \
                contextlib.redirect_stdout(text), self.assertRaises(SystemExit) as end:
            quiet_play.main()
        self.assertEqual(end.exception.code, 0)
        shown = ' '.join(text.getvalue().split())
        for words in ('press LUp~2', 'press R0.5/-0.25+L1~1', 'press L2:0.5~1', 'release L0/0'):
            self.assertIn(words, shown)

    def test_a_stick_command_is_sent_as_it_was_given(self):
        line = 'press LUp+R0.5/-0.25+L2:0.5~0.1'
        with mock.patch.object(play_control, 'pipe', return_value='ok\n') as pipe:
            self.assertEqual(quiet_play.send(argparse.Namespace(pid=1234), line), 'ok')
        self.assertEqual(pipe.call_args.args[1], line)

    def test_unknown_use_is_never_taken_for_unused(self):
        self.assertFalse(quiet_play.unused(None))
        self.assertFalse(quiet_play.unused({}))
        self.assertFalse(quiet_play.unused({'test_run_used': '0', 'focused': '1'}))
        self.assertTrue(quiet_play.unused({'test_run_used': '0', 'focused': '0'}))

    def test_close_does_nothing_to_a_process_that_is_not_a_test_run(self):
        with mock.patch.object(play_control, 'pipe', return_value='focused 0\n') as pipe, \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(quiet_play.close(1234), 1)
        self.assertEqual([call.args[1] for call in pipe.call_args_list], ['status'])

    def test_a_watched_run_stops_and_closes_when_gpu_1_is_in_use(self):
        looks = iter([[], ['77 D:\\Projects\\other\\target\\release\\game.exe']])
        original = quiet_play.play

        def play(arguments):
            arguments.watch = True
            return original(arguments)
        with mock.patch.object(quiet_gpu, 'look', lambda _: next(looks, [])), \
                mock.patch.object(quiet_play, 'WATCH_EVERY', 0.3), \
                mock.patch.object(quiet_play, 'play', play):
            code, said, lines = self.play(seconds=10)
        self.assertEqual(code, 1)
        self.assertIn('STOPPED: GPU 1 is in use: 77 D:\\Projects\\other', said)
        self.assertIn('quit', lines)

    def test_gpu_1_is_busy_only_with_a_game_or_test_that_is_not_ours(self):
        listed = quiet_gpu.parse(
            '00000000:04:00.0, 10, D:\\Projects\\psxrs\\target\\release\\psxrs-build.exe\n'
            '00000000:04:00.0, 11, C:\\x\\lift-image.exe\n'
            '00000000:04:00.0, 12, C:\\Program Files\\Claude\\claude.exe\n'
            '00000000:04:00.0, 13, C:\\Users\\a\\.cargo\\bin\\cargo.exe\n'
            '00000000:02:00.0, 14, D:\\Projects\\nxrs\\target\\nxrs.exe\n'
            '00000000:04:00.0, 15, E:\\Games\\shadps4.exe\n')
        family = quiet_gpu.parents('Node,ParentProcessId,ProcessId\nPC,1,10\nPC,10,11\nPC,1,15\n')
        ours = quiet_gpu.descendants(10, family)
        self.assertEqual(ours, {10, 11})
        self.assertEqual(quiet_gpu.busy(listed, ours), ['15 E:\\Games\\shadps4.exe'])

    def test_send_goes_only_to_an_unused_test_run(self):
        run = 'focused 0\ntest_run D:\\r\ntest_run_used 0\ntest_run_audio silent\n'
        for status, sent in [(run, True), (run.replace('used 0', 'used 1'), False),
                             ('focused 0\n', False), (None, False)]:
            def pipe(_, line, timeout=10.0):
                if status is None:
                    raise TimeoutError('no reply')
                return status if line == 'status' else 'ok\n'
            with mock.patch.object(play_control, 'pipe', side_effect=pipe) as called, \
                    contextlib.redirect_stdout(io.StringIO()):
                code = quiet_play.send_one(1234, 'press Cross~0.3')
            lines = [call.args[1] for call in called.call_args_list]
            self.assertEqual(code, 0 if sent else 1)
            self.assertEqual(lines, ['status', 'press Cross~0.3'] if sent else ['status'])


if __name__ == '__main__':
    if sys.argv[1:2] == ['host']:
        host(sys.argv[2], sys.argv[3], int(sys.argv[4]), sys.argv[5] == '1', int(sys.argv[6]))
    else:
        unittest.main()
