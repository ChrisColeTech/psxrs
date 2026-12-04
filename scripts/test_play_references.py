"""Capture discovery for the contact sheets and preflight refusals, without live input."""
import json
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import play
import play_artifacts
import play_preflight
import play_sheet


class Captures(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()

    def png(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        play_sheet.png_rgb(path, bytes((20, 30, 40)) * 64 * 36, 64, 36)
        return path

    def test_nested_three_and_four_digit_captures_are_found_from_metadata(self):
        for digits in ('001', '1000'):
            folder = self.root / digits
            shot = self.png(folder / 'game' / 'captures' / (digits + '-title.png'))
            (folder / 'steps.jsonl').write_text(json.dumps(dict(
                capture=shot.relative_to(folder).as_posix(), t=3.5)) + '\n')
            self.assertEqual(play_artifacts.screenshots(folder), [(shot, 3.5)])

    def test_capture_metadata_cannot_escape_run(self):
        (self.root / 'steps.jsonl').write_text('{"capture":"../outside.png","t":1}\n')
        with self.assertRaisesRegex(ValueError, 'escapes run'):
            play_artifacts.screenshots(self.root)

    def test_unsupported_flags_and_seed_are_named_before_source_or_gpu_checks(self):
        for flag, value in (('stall', 30), ('diag', 'render'), ('faults', True)):
            for backend in ('shell', 'lift', 'native'):
                scenario = dict(backend=backend, seconds=5, steps=[])
                args = types.SimpleNamespace(**{flag: value})
                with mock.patch('play_lift.start') as start:
                    with self.assertRaisesRegex(SystemExit, '--' + flag + ' unsupported'):
                        play.start(args, scenario, 'fixture')
                    start.assert_not_called()
        why = play_preflight.unsupported(types.SimpleNamespace(),
                                         dict(backend='lift', save_seed='ignored', seconds=1))
        self.assertIn('save-seed', why)

    def test_play_and_smoke_scenarios_have_explicit_purposes(self):
        scenarios = play.load_scenarios()
        for title in ('tetris', 'neptunia'):
            self.assertEqual(scenarios[title + '-play']['purpose'], 'play')
            self.assertEqual(scenarios[title + '-smoke']['purpose'], 'smoke')
            self.assertEqual(scenarios[title + '-smoke']['steps'], ['wait 25', 'shot boot'])


if __name__ == '__main__':
    unittest.main()
