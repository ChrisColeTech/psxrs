"""End-to-end harness lifecycle with fake owned process/pipe/GPU (no owner queries)."""
import contextlib
import io
import json
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import play_lift
import play_report
import play_result
import play_screens


class Lifecycle(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        (self.root / 'lift-image.exe').write_bytes(b'fixture image')
        self.exe = self.root / 'host.exe'
        self.exe.write_bytes(b'fixture host')
        self.folder = self.root / 'run'
        self.args = types.SimpleNamespace(env=[], real_save=False, seconds=None)
        self.scenario = dict(backend='lift', seconds=10, steps=['watch'],
                             purpose='route-observation',
                             route=[dict(screen='title', press='Cross')],
                             match=dict(screens={}), references=str(self.root), checks={})
        self.process = mock.Mock(pid=123, args=[str(self.exe)])
        self.process.poll.return_value = None
        def wait(timeout):
            self.process.poll.return_value = 0
            return 0
        self.process.wait.side_effect = wait
        self.gpu = mock.Mock()
        self.gpu.start_check.return_value = None
        self.watcher = self.gpu.Watcher.return_value
        self.watcher.found = None
        self.watcher.is_alive.return_value = False
        self.sent = []

    def pipe(self, pid, line, timeout):
        self.assertEqual(pid, 123)
        self.sent.append(line)
        if line == 'status':
            return 'frame 3\nfps 60\n'
        if line.startswith('release '):
            return 'released ' + line[8:]
        if line == 'quit':
            return 'quitting'
        return 'error: rejected'

    def run_fixture(self, seen=None, render=play_report.write):
        matcher = mock.Mock()
        matcher.close.return_value = None
        with contextlib.ExitStack() as stack:
            for target, options in [
                ('play_lift.environment', dict(return_value={})),
                ('play_lift.preflight', dict(return_value=None)),
                ('play_lift.subprocess.Popen', dict(return_value=self.process)),
                ('play_lift_run.Load', dict(return_value=types.SimpleNamespace(percent=lambda: 0))),
                ('quiet_play.foreground', dict(return_value=(1, 1))),
                ('quiet_play.check_start', dict(return_value=None)),
                ('play_lift_run.QuietRun.land', dict(return_value=None)),
                ('play_screens.Matcher', dict(return_value=matcher)),
                ('play_screens.seen', dict(side_effect=seen)),
                ('play_control.pipe', dict(side_effect=self.pipe)),
                ('play_result.render', dict(side_effect=render)),
            ]:
                stack.enter_context(mock.patch(target, **options))
            stack.enter_context(contextlib.redirect_stdout(io.StringIO()))
            play_lift.start(self.args, self.scenario, 'fixture', self.root,
                            self.exe, self.folder, gpu=self.gpu)
        return json.loads((self.folder / 'result.json').read_text())

    def test_failed_route_cleans_and_reports_failure_without_watch_capture(self):
        result = self.run_fixture(seen=play_screens.Missing('title absent'))
        self.assertEqual(result['route_result']['stage'], 'title')
        self.assertEqual(result['route_result']['verdict'], 'failed')
        self.assertEqual(result['steps_done'], 0)
        self.assertEqual(self.sent, ['quit'])
        self.assertFalse(result['success'])
        self.assertEqual(result['report_status'], 'complete')
        self.process.wait.assert_called_once()

    def test_failed_generic_press_releases_then_quits_and_preserves_checks_metadata(self):
        self.scenario.update(route=[], steps=['press Cross', 'press Square'])
        result = self.run_fixture()
        self.assertEqual(self.sent, ['status', 'status', 'press Cross', 'release Cross', 'quit'])
        self.assertIn('reply missing/rejected', result['step_error'])
        self.assertFalse(result['success'])
        meta = json.loads((self.folder / 'run.json').read_text())
        self.assertEqual(meta['checks'], {})
        self.assertEqual(meta['definition']['steps'], self.scenario['steps'])
        self.assertEqual(meta['save_origin'], 'fresh isolated run root')
        self.assertEqual(meta['env'], {})

    def test_report_failure_happens_after_owned_player_cleanup(self):
        def broken(folder):
            self.assertEqual(self.process.poll(), 0)
            raise OSError('encoder failed')
        result = self.run_fixture(seen=play_screens.Missing('title absent'), render=broken)
        self.assertEqual(result['report_status'], 'failed')
        self.assertEqual(play_result.exit_code(self.folder), 1)
        self.assertEqual(self.sent[-1], 'quit')

    def test_empty_interrupt_message_is_still_failed_after_cleanup(self):
        result = self.run_fixture(seen=KeyboardInterrupt())
        self.assertIn('KeyboardInterrupt', result['step_error'])
        self.assertFalse(result['success'])
        self.assertEqual(self.sent[-1], 'quit')


if __name__ == '__main__':
    unittest.main()
