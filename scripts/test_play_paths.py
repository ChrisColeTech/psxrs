"""CPU-only relocation/default tests; no process, window or device."""
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play
import play_lift
import play_paths


class Paths(unittest.TestCase):
    def test_local_application_data_default(self):
        with tempfile.TemporaryDirectory(prefix='psxrs refs spaces ') as root:
            expected = Path(root) / 'psxrs' / 'references'
            self.assertEqual(play_paths.references_root({'LOCALAPPDATA': root}), expected)

    def test_override_applies_to_routes_and_control_inputs(self):
        with tempfile.TemporaryDirectory(prefix='psxrs refs spaces ') as root:
            root = str(Path(root).resolve())
            with mock.patch.dict(os.environ, {'PSXRS_REFERENCES_DIR': root}, clear=True):
                scenarios = play.load_scenarios()
            observe = scenarios['neptunia-observe']
            self.assertEqual(Path(observe['references']), Path(root) / 'neptunia')
            self.assertEqual(Path(observe['controlled']['tutorial_reference']),
                             Path(root) / 'neptunia-tutorial.png')
            self.assertEqual(Path(observe['controlled']['loading_reference']),
                             Path(root) / 'neptunia-loading.png')
            self.assertEqual(observe['controlled']['mode'], 'observation')
            self.assertEqual(scenarios['tetris-controlled']['source'], 'target/packages/tetris-slots')
            self.assertEqual(observe['source'], 'target/packages/neptunia-slots')

    def test_explicit_absolute_reference_is_preserved(self):
        with tempfile.TemporaryDirectory() as root:
            absolute = str(Path(root) / 'custom.png')
            scenario = {'controlled': {'tutorial_reference': absolute}}
            self.assertEqual(play_paths.resolve_references(scenario)['controlled']['tutorial_reference'], absolute)

    def test_reference_setting_is_not_a_runtime_option(self):
        env = play_lift.environment({}, [], {'PSXRS_REFERENCES_DIR': 'custom', 'PATH': 'kept'})
        self.assertEqual(env, {'PATH': 'kept'})
        with self.assertRaises(SystemExit):
            play_lift.environment({}, [], {'PSXRS_UNREVIEWED': '1'})

    def test_active_configuration_contains_no_retired_output_root(self):
        text = play.SCENARIOS.read_text()
        for retired in ('accepted-', 'retired-worktrees', 'target\\references', 'build\\play'):
            self.assertNotIn(retired, text)


if __name__ == '__main__':
    unittest.main()
