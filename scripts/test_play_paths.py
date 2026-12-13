"""CPU-only scenario and environment tests; no process, window or device."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play
import play_lift
import play_steps


class Scenarios(unittest.TestCase):
    def test_a_runs_environment_has_only_the_intended_psxrs_variables(self):
        env = play_lift.environment({}, [], {'PSXRS_REFERENCES_DIR': 'custom', 'PATH': 'kept'})
        self.assertEqual(env, {'PATH': 'kept'})
        with self.assertRaises(SystemExit):
            play_lift.environment({}, [], {'PSXRS_UNREVIEWED': '1'})

    def test_active_configuration_contains_no_retired_output_root(self):
        text = play.SCENARIOS.read_text()
        for retired in ('accepted-', 'retired-worktrees', 'target\\references', 'build\\play'):
            self.assertNotIn(retired, text)

    def test_lift_scenarios_are_timed_sequences_without_pixel_reading(self):
        """The harness drives and takes pictures, like nxrs's (owner, 2026-12-04): no screen
        route, reference, controlled observer or check reads a picture."""
        for name, scenario in play.load_scenarios().items():
            if scenario['backend'] != 'lift':
                continue
            for key in ('route', 'match', 'references', 'controlled', 'checks', 'dialog'):
                self.assertNotIn(key, scenario, name)
            steps = play_steps.expand(scenario['steps'])
            if name == 'fl60-restore-probe':
                self.assertTrue(scenario['requires_snapshot'])
                self.assertEqual(steps, [('wait 22', 0), ('watch', 0)])
                self.assertEqual(scenario['seconds'], 600)
                steps = steps[:-1]  # Only this terminal, bounded operator watch is allowed.
            if name in ('fl60-restore-scout', 'fl60-source-probe'):
                self.assertTrue(scenario['requires_snapshot'])
                special = [pair for pair in steps if pair[0].startswith(('checkpoint', 'scout-'))]
                expected = ['checkpoint Continue', 'checkpoint pier', 'checkpoint move',
                            'checkpoint Circle']
                if name == 'fl60-restore-scout':
                    expected.append('scout-neon')
                self.assertEqual(special, [(s, 0) for s in expected])
                steps = [pair for pair in steps if pair not in special]
            drives = ('wait', 'shot', 'press', 'release', 'key', 'unkey', 'motion')
            self.assertTrue(all(step.split()[0] in drives
                                for step, _ in steps), name)
            planned = sum(settle for _, settle in steps) + sum(
                float(step.split()[1]) for step, _ in steps if step.startswith('wait '))
            self.assertLess(planned, scenario['seconds'], name)

    def test_a_group_of_steps_repeats(self):
        self.assertEqual(play_steps.expand(['(press A ; 1 | shot x) * 2', 'wait 3']),
                         [('press A', 1.0), ('shot x', 0.0)] * 2 + [('wait 3', 0.0)])
        self.assertEqual(play_steps.expand(['(press B ; 0.5 * 2 | shot y) * 1']),
                         [('press B', 0.5), ('press B', 0.5), ('shot y', 0.0)])


if __name__ == '__main__':
    unittest.main()
