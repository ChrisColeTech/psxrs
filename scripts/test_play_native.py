"""Native routing and report regression tests: no title, GPU or window."""
import contextlib
import io
import json
import subprocess
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import play
import play_native


class Native(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.source = self.root / 'package'
        self.source.mkdir()
        self.app0 = self.root / 'app0'
        self.app0.mkdir()
        (self.app0 / 'eboot.bin').write_bytes(b'fixture')
        (self.source / 'manifest.json').write_text('{"backend":"native"}', encoding='utf-8')
        self.exe = self.root / 'native-run.exe'
        self.exe.write_bytes(b'fixture host')
        self.scenario = dict(backend='native', headless=True, source=str(self.source),
                             app0=str(self.app0), seconds=1, steps=[])
        self.args = types.SimpleNamespace(source=None, exe=str(self.exe), option=[],
                                          ab_lanes=False, label='fixture', real_save=False,
                                          seconds=1, env=[])

    def test_native_dispatch_never_starts_the_shell(self):
        with mock.patch.object(play_native, 'start', return_value=self.root) as native:
            self.assertEqual(play.start(self.args, self.scenario, 'fixture'), self.root)
        native.assert_called_once()
        self.assertEqual(native.call_args.args[4], self.exe)

    def test_unknown_backend_is_not_silently_a_shell(self):
        with self.assertRaisesRegex(SystemExit, 'unknown backend'):
            play.start(self.args, dict(self.scenario, backend='typo'), 'fixture')

    def test_native_image_hash_mismatch_starts_nothing(self):
        self.args.image_sha256 = '0' * 64
        with mock.patch.object(play_native.subprocess, 'Popen') as spawn:
            with self.assertRaisesRegex(SystemExit, 'native app.exe image'):
                play_native.start(self.args, self.scenario, 'fixture', self.source,
                                  self.exe, self.root / 'run')
        spawn.assert_not_called()
        self.assertFalse((self.root / 'run').exists())

    def test_preflight_rejects_lift_and_interactive_routes(self):
        self.assertIsNone(play_native.preflight(self.scenario, self.source))
        for change in (dict(headless=False), dict(steps=['press Cross']),
                       dict(route=[dict(screen='title')])):
            self.assertIn('interactive', play_native.preflight(dict(self.scenario, **change),
                                                               self.source))
        (self.source / 'manifest.json').write_text('{"backend":"lift"}', encoding='utf-8')
        self.assertIn('native package', play_native.preflight(self.scenario, self.source))

    def run_fixture(self, timeout):
        process = mock.Mock()
        process.wait.side_effect = ([subprocess.TimeoutExpired('native-run', 1), 9]
                                    if timeout else [7])

        def spawn(command, **kwargs):
            self.assertEqual(command, [str(self.exe), str(self.source)])
            self.assertEqual(kwargs['env']['PSXRS_NATIVE_EXEC'], '1')
            self.assertEqual(kwargs['env']['PSXRS_APP0'], str(self.app0))
            self.assertIn(str(self.root), kwargs['env']['PSXRS_RUN_ROOT'])
            kwargs['stdout'].write(b'native import: fixture\nnative import trap: exact stop\n')
            return process

        folder = self.root / 'run'
        with mock.patch.object(play_native.subprocess, 'Popen', side_effect=spawn), \
                mock.patch.object(play_native.play_lift, 'environment', return_value={}), \
                contextlib.redirect_stdout(io.StringIO()):
            play_native.start(self.args, self.scenario, 'fixture', self.source, self.exe, folder)
        report = json.loads((folder / 'report.json').read_text(encoding='utf-8'))
        self.assertEqual(report['backend'], 'native')
        self.assertEqual(report['metrics']['backend'], 'native')
        self.assertEqual(report['native_imports'], 1)
        self.assertFalse(report['first_flip'])
        self.assertIn('backend: `native`', (folder / 'report.md').read_text(encoding='utf-8'))
        return process, report

    def test_failed_native_run_keeps_exact_stop_in_shared_report(self):
        process, report = self.run_fixture(False)
        process.kill.assert_not_called()
        self.assertEqual(report['outcome'], 'failed')
        self.assertEqual(report['process_outcome'], 'exited')
        self.assertFalse(report['success'])
        self.assertEqual(report['exit_code'], 7)
        self.assertEqual(report['step_error'], 'native import trap: exact stop')

    def test_timeout_kills_only_the_owned_process_and_is_not_completion(self):
        process, report = self.run_fixture(True)
        process.kill.assert_called_once_with()
        self.assertEqual(report['outcome'], 'failed')
        self.assertEqual(report['process_outcome'], 'timeout')
        self.assertEqual(report['step_error'], 'bounded timeout')


if __name__ == '__main__':
    unittest.main()
