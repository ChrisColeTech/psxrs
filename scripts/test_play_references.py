"""Reference/checkpoint preflight and actual nested capture discovery, without live input."""
import json
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

import play
import play_artifacts
import play_lift
import play_preflight
import play_route
import play_sheet


class References(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.checkpoints = self.root / 'references.json'
        patch = mock.patch('play_route.CHECKPOINTS', self.checkpoints)
        patch.start()
        self.addCleanup(patch.stop)

    def png(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        play_sheet.png_rgb(path, bytes((20, 30, 40)) * 64 * 36, 64, 36)
        return path

    def scenario(self):
        self.png(self.root / 'title.png')
        return dict(backend='lift', seconds=20, steps=[], references=str(self.root),
                    match=dict(screens=dict(title='title.png')),
                    route=[dict(screen='title', limit=10, wait=5, press='Cross')])

    def test_nested_three_and_four_digit_captures_record_from_metadata(self):
        for digits in ('001', '1000'):
            folder = self.root / digits
            shot = self.png(folder / 'game' / 'captures' / (digits + '-title.png'))
            (folder / 'steps.jsonl').write_text(json.dumps(dict(
                capture=shot.relative_to(folder).as_posix(), t=3.5)) + '\n')
            self.assertEqual(play_artifacts.screenshots(folder), [(shot, 3.5)])
            stored = play_route.record(folder, 'fixture', {'title': 'Title'}, reviewed=True)
            self.assertEqual(stored, ['title'])
            reference = play_route.load()['fixture']['title']
            self.assertEqual(reference['shot'], shot.relative_to(folder).as_posix())
            self.assertTrue(reference['reviewed'])

    def test_checkpoint_requires_independent_review_and_every_declared_capture(self):
        folder = self.root / 'run'
        self.png(folder / 'game' / 'captures' / '001-title.png')
        with self.assertRaisesRegex(ValueError, '--reviewed'):
            play_route.record(folder, 'fixture', {'title': 'Title'})
        self.assertFalse(self.checkpoints.exists())
        with self.assertRaisesRegex(ValueError, 'missing declared captures: play'):
            play_route.record(folder, 'fixture', {'title': 'Title', 'play': 'Board'}, reviewed=True)
        self.assertFalse(self.checkpoints.exists())

    def test_unreadable_checkpoint_leaves_existing_references_intact(self):
        self.checkpoints.write_text('{"kept":{}}')
        before = self.checkpoints.read_bytes()
        (self.root / '001-title.png').write_bytes(b'not png')
        with self.assertRaisesRegex(ValueError, 'unreadable'):
            play_route.record(self.root, 'fixture', {'title': 'Title'}, reviewed=True)
        self.assertEqual(self.checkpoints.read_bytes(), before)

    def test_missing_capture_and_missing_reference_are_inconclusive_not_pass(self):
        shot = self.png(self.root / '001-title.png')
        rows = play_route.check(self.root, 'fixture', {'title': 'Title', 'play': 'Board'}, [shot])
        self.assertEqual(len(rows), 2)
        self.assertTrue(all(row['off'] is None for row in rows))
        self.assertEqual({row['why'] for row in rows},
                         {'missing declared capture', 'no reference yet'})

    def test_duplicate_named_capture_is_not_silently_chosen(self):
        self.png(self.root / '001-title.png')
        self.png(self.root / 'game' / 'captures' / '002-title.png')
        with self.assertRaisesRegex(ValueError, 'ambiguous'):
            play_route.record(self.root, 'fixture', {'title': 'Title'}, reviewed=True)

    def test_capture_metadata_cannot_escape_run(self):
        (self.root / 'steps.jsonl').write_text('{"capture":"../outside.png","t":1}\n')
        with self.assertRaisesRegex(ValueError, 'escapes run'):
            play_artifacts.screenshots(self.root)

    def test_checkpoint_output_inside_checkout_is_refused_without_writes(self):
        inside = Path(play_route.__file__).parent / 'must-not-create.json'
        with mock.patch('play_route.CHECKPOINTS', inside):
            with self.assertRaisesRegex(ValueError, 'external reference directory'):
                play_route.record(self.root, 'fixture', {'title': 'Title'}, reviewed=True)
        self.assertFalse(inside.exists())

    def test_reference_snapshot_records_content_hash_and_dimensions(self):
        scenario = self.scenario()
        records = play_preflight.references(scenario)
        self.assertEqual(records[0]['dimensions'], [64, 36])
        self.assertEqual(records[0]['sha256'], play_preflight.sha256(self.root / 'title.png'))

    def test_missing_or_corrupt_screen_refuses_before_spawn(self):
        scenario = self.scenario()
        args = types.SimpleNamespace(real_save=False, seconds=None)
        (self.root / 'lift-image.exe').write_bytes(b'image')
        for bad in ('absent.png', 'broken.png', 'broken.json'):
            (self.root / 'broken.png').write_bytes(b'bad')
            (self.root / 'broken.json').write_text('{}')
            scenario['match']['screens']['title'] = bad
            why = play_lift.preflight(args, scenario, self.root)
            self.assertIn('reference', why)

    def test_unknown_score_and_invalid_region_are_preflight_errors(self):
        scenario = self.scenario()
        scenario['route'][0]['need'] = ['typo >= 10']
        with self.assertRaisesRegex(ValueError, 'required score'):
            play_preflight.references(scenario)
        scenario['route'][0].pop('need')
        scenario['match']['parts'] = dict(box=dict(region=[.8, 0, .5, 1], refs=['title.png']))
        with self.assertRaisesRegex(ValueError, 'outside image'):
            play_preflight.references(scenario)

    def test_reference_path_traversal_is_refused(self):
        scenario = self.scenario()
        scenario['match']['screens']['title'] = '../outside.png'
        with self.assertRaisesRegex(ValueError, 'escapes reference'):
            play_preflight.references(scenario)

    def test_strict_neptunia_missing_manifest_fails_before_tutorial_decode(self):
        scenario = dict(steps=[], controlled=dict(kind='neptunia',
                        tutorial_reference=str(self.root / 'tutorial.png'),
                        response_references=str(self.root / 'neptunia-controls.json')))
        with mock.patch('play_png.decode') as decode:
            with self.assertRaisesRegex(ValueError, 'missing reference.*neptunia-controls'):
                play_preflight.references(scenario)
            decode.assert_not_called()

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

    def test_current_routes_smokes_and_observation_have_explicit_purposes(self):
        scenarios = play.load_scenarios()
        for title in ('tetris', 'neptunia'):
            self.assertEqual(scenarios[title+'-route']['purpose'], 'route')
            self.assertEqual(scenarios[title+'-route']['steps'], [])
            self.assertEqual(scenarios[title+'-smoke']['route'], [])
            self.assertEqual(scenarios[title+'-controlled']['purpose'], 'controlled')
        self.assertEqual(scenarios['neptunia-observe']['purpose'], 'observation')


if __name__ == '__main__':
    unittest.main()
