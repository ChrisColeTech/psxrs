"""Scenario failure propagation and interval eligibility; CPU fixtures only."""
import json
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import play
import play_report
import play_result
import play_steps


class Trust(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        self.meta = dict(scenario='fixture', backend='lift', source='fake', checks={},
                         window=[300, 590], host_sha256='host', image_sha256='image')
        (self.folder / 'run.json').write_text(json.dumps(self.meta))

    def result(self, **extra):
        return dict(exit_code=0, seconds=1, steps_done=0, steps=0, **extra)

    def finish(self, result):
        def render(folder, timeout=None, part='report'):  # in-process, same two parts
            (play_report.write if part == 'report' else play_report.write_sheets)(folder)
        with mock.patch('play_result.render', side_effect=render):
            success = play_result.finish(self.folder, result)
        saved = json.loads((self.folder / 'result.json').read_text())
        self.assertEqual(play_result.exit_code(self.folder), 0 if success else 1)
        return saved

    def test_unfinished_steps_fail_even_a_zero_player_exit(self):
        result = self.result()
        result.update(steps_done=3, steps=5)
        saved = self.finish(result)
        self.assertFalse(saved['success'])
        self.assertEqual(saved['report_status'], 'complete')
        self.assertIn('required steps incomplete', saved['failure_reasons'])

    def test_no_empty_window_fallback_or_menu_fps(self):
        (self.folder / 'metrics-1.csv').write_text(
            '#seconds,frames,fps,private_mb,input_events,captures,lifecycle\n'
            '1,60,60,10,0,0,1\n2,120,60,11,0,0,1\n')
        measured = play_report.metrics(self.folder, [300, 590])
        self.assertIsNone(measured['fps_mean'])
        self.assertEqual(measured['selected_rows'], 0)
        self.finish(self.result())
        report = json.loads((self.folder / 'report.json').read_text())
        self.assertIsNone(report['metrics']['fps_mean'])

    def test_runtime_fault_only_in_player_output_fails_final_report(self):
        (self.folder / 'player.out.txt').write_text(
            'lift progress 10000 ms: tick\n'
            'sceVideoOutSubmitFlip: Vulkan surface capability query failed '
            'with VkResult -1000000000\n')
        saved = self.finish(self.result())
        self.assertFalse(saved['success'])
        fault = saved['runtime_faults'][0]
        self.assertEqual((fault['file'], fault['line']), ('player.out.txt', 2))
        self.assertIn('VkResult -1000000000', (self.folder / 'report.md').read_text())

    def test_report_exception_cannot_leave_success_json(self):
        with mock.patch('play_result.render', side_effect=RuntimeError('bad PNG')):
            self.assertFalse(play_result.finish(self.folder, self.result()))
        for name in ('result.json', 'report.json'):
            saved = json.loads((self.folder / name).read_text())
            self.assertFalse(saved['success'])
            self.assertEqual(saved['report_status'], 'failed')
        self.assertEqual(play_result.exit_code(self.folder), 1)

    def test_encoder_failure_retains_already_scanned_runtime_faults(self):
        (self.folder / 'player.out.txt').write_text('lift import failed: fixture\n')
        with mock.patch('play_report.sheets', side_effect=OSError('encode failed')):
            saved = self.finish(self.result())
        self.assertFalse(saved['success'])
        # A contact-sheet failure is recorded but is not the verdict; the fault still is.
        self.assertEqual(saved['report_status'], 'complete')
        self.assertTrue(saved['sheets_status'].startswith('failed: encode failed'))
        self.assertIn('runtime faults in final logs', saved['failure_reasons'])
        self.assertIn('lift import failed', saved['runtime_faults'][0]['text'])

    def test_slow_sheets_never_fail_a_clean_verdict(self):
        with mock.patch('play_report.sheets', side_effect=TimeoutError('sheets exceeded 1 s')):
            saved = self.finish(self.result())
        self.assertEqual(saved['report_status'], 'complete')
        self.assertTrue(saved['sheets_status'].startswith('failed'))
        self.assertNotIn('report failure', ' '.join(saved['failure_reasons']))

    def test_a_clean_run_passes_with_no_picture_read(self):
        """The harness drives, agents judge the sheets (owner, 2026-12-04): no crash, no hang
        and the steps done make a pass; nothing in the run decides from a picture."""
        saved = self.finish(self.result())
        self.assertEqual(saved['failure_reasons'], [])
        self.assertTrue(saved['success'])
        self.assertIn('read the sheets', (self.folder / 'report.md').read_text())

    def test_release_failure_and_changed_image_are_not_success(self):
        for extra in (dict(cleanup_errors=['release Cross rejected']),
                      dict(image_unchanged=False)):
            self.assertFalse(self.finish(self.result(**extra))['success'])

    def test_zero_exit_with_unexecuted_required_steps_is_failure(self):
        result = self.result()
        result.update(steps_done=1, steps=2)
        self.assertIn('required steps incomplete', self.finish(result)['failure_reasons'])

    def test_required_wait_cannot_be_silently_shortened_to_run_limit(self):
        run = play_steps.Run(self.folder, mock.Mock(), [], 10)
        run.started = 0
        try:
            with mock.patch('play_steps.time.monotonic', return_value=9), \
                    mock.patch('play_steps.time.sleep') as sleep:
                with self.assertRaisesRegex(TimeoutError, 'required wait'):
                    run.settle(5)
                sleep.assert_called_once_with(1)
        finally:
            run.events.close()

    def test_cli_returns_result_failure_after_start_returns_folder(self):
        (self.folder / 'result.json').write_text('{"success":false}')
        with mock.patch('sys.argv', ['play.py', 'fixture']), \
                mock.patch('play.load_scenarios', return_value={'fixture': {}}), \
                mock.patch('play.start', return_value=self.folder):
            self.assertEqual(play.main(), 1)

    def test_generic_inputs_reject_bad_acknowledgements(self):
        for word, rest in (('press', 'Cross'), ('release', 'Cross'), ('touch', '1 2 .1')):
            for reply in (None, 'ok', 'error: unavailable'):
                run = play_steps.Run(self.folder, mock.Mock(), [], 10)
                try:
                    with mock.patch.object(run, 'control', return_value=reply):
                        with self.assertRaisesRegex(ValueError, 'reply missing/rejected'):
                            run.step(word, rest, word + ' ' + rest)
                finally:
                    run.events.close()

    def test_default_hold_and_timed_grammar_preserved_with_cleanup(self):
        run = play_steps.Run(self.folder, mock.Mock(pid=1), [], 10)
        run.process.poll.return_value = None
        sent = []
        def pipe(pid, line, timeout, sock_dir=None):
            sent.append(line)
            return ('pressed ' if line.startswith('press ') else 'released ') + line
        try:
            with mock.patch('play_control.pipe', side_effect=pipe):
                run.step('press', 'Cross', 'press Cross')
                self.assertEqual(sent, ['press Cross'])
                run.step('press', 'LLeft~0.3', 'press LLeft~0.3')
                self.assertEqual(run.release_inputs(), [])
            self.assertEqual(sent, ['press Cross', 'press LLeft~0.3',
                                    'release Cross', 'release LLeft'])
        finally:
            run.events.close()

    def test_lost_press_reply_still_attempts_release(self):
        run = play_steps.Run(self.folder, mock.Mock(pid=1), [], 10)
        run.process.poll.return_value = None
        try:
            with mock.patch('play_control.pipe', side_effect=[TimeoutError('lost'),
                                                            'released Cross']) as pipe:
                with self.assertRaises(ValueError):
                    run.step('press', 'Cross', 'press Cross')
                self.assertEqual(run.release_inputs(), [])
            self.assertEqual(pipe.call_args_list[-1].args[1], 'release Cross')
        finally:
            run.events.close()

    def test_cleanup_never_contacts_exited_process_pid(self):
        run = play_steps.Run(self.folder, mock.Mock(pid=1), [], 10)
        run.process.poll.return_value = 0
        run.pending.add('Cross')
        try:
            with mock.patch('play_control.pipe') as pipe:
                self.assertEqual(run.release_inputs(), [])
                pipe.assert_not_called()
        finally:
            run.events.close()


if __name__ == '__main__':
    unittest.main()
