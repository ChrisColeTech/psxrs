"""C2 strict sustained combat cycles (lock-on, 3 attacks, moves, camera): fakes only."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_activity
import play_controls
from test_play_controls import Run


class Observer:
    """States from a scripted list; its combat checker's measures from others: `responses`
    for presses (moves, camera, lock-on), `hits` for attacks ('hit', 'miss' or 'defeat')."""
    def __init__(self, states, responses, hits=()):
        self.states, self.script, self.combat = iter(states), iter(responses), self
        self.hits = iter(hits)
        self.responses = dict(attack=dict(progress_drop=0.2))  # as play_combat.Combat
    def observe(self, path): return dict(next(self.states, dict(state='unknown')))
    def dots(self, row): return (0.0, 0.0, 10, 20.0, -30.0)  # nearest enemy up-right
    def ready(self, kind, row): return row['state'] == 'play'
    def measure(self, kind, base, before, after):
        if kind == 'attack':
            hit = next(self.hits, 'hit')
            return dict(kind=kind, change=0.12 if hit == 'hit' else 0.0, baseline=0.0,
                        min_change=0.03, margin=0.02, passed=hit == 'hit',
                        defeated=hit == 'defeat', gone=hit == 'defeat')
        passed = next(self.script, False)
        return dict(kind=kind, change=30 if passed else 12, baseline=5, min_change=20,
                    margin=10, passed=passed)


class StrictCycles(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)

    def controller(self, states, responses, hits=(), seconds=60):
        spec = dict(kind='neptunia', sustain=seconds)
        return play_controls.Controller(Run(self.folder), spec,
                                        Observer(states, responses, hits))

    def drive(self, **options):
        play = dict(state='play', overlay_gone=True)
        options.setdefault('responses', [True] * 400)
        self.controller([dict(state='tutorial')] * 2 + [play] * 1200, **options).drive()
        return play_activity.load(self.folder)

    def test_one_hit_per_lock_on_cycle_proves_its_attacks_and_hp_progresses(self):
        result = self.drive(hits=['miss', 'hit', 'miss'] * 20)  # one hit in every three
        stats = result['sustained']
        self.assertEqual(stats['reason'], 'sustained budget completed')
        self.assertGreaterEqual(stats['cycles'], 2)
        self.assertEqual((stats['mismatches'], stats['cycle_failures']), (0, 0))
        self.assertTrue(stats['progressed'])
        self.assertTrue(result['sustained_verified'])
        self.assertTrue(result['input_response_verified'])
        presses = [a for a in result['actions'] if a['kind'] in ('move_left', 'camera')]
        self.assertTrue(all(a['measured']['baseline'] == 5 for a in presses))
        table = '\n'.join(play_activity.markdown(result, dict(rows=[], flips=0, seconds=0,
                                                              fps=None, faults=[],
                                                              frame_source='-',
                                                              accepted_presents='-',
                                                              ps5_submit_counters='-')))
        self.assertIn('| 30 / 5 (20, 10) |', table)  # each response beside its baseline

    def test_a_cycle_of_misses_fails_but_a_defeat_counts_as_its_hit(self):
        result = self.drive(hits=['miss'] * 3 + ['miss', 'defeat', 'miss'] * 20)
        stats = result['sustained']
        self.assertEqual(stats['cycle_failures'], 1)
        self.assertGreaterEqual(stats['defeats'], 1)
        self.assertFalse(result['sustained_verified'])

    def test_a_no_target_cycle_moves_toward_an_enemy_and_is_not_a_failed_response(self):
        # probes (3), then a cycle whose lock-on finds no bar, then every lock-on finds one
        result = self.drive(responses=[True] * 3 + [False] + [True] * 400, seconds=120)
        stats = result['sustained']
        self.assertEqual((stats['no_target'], stats['cycle_failures']), (1, 0))
        self.assertTrue(stats['engaged'])
        self.assertEqual(len(stats['approaches']), 1)
        approach = [a for a in result['actions'] if a['kind'] == 'approach'][0]
        self.assertEqual(approach['command'], 'press L0.67/1.00~1')  # toward (20, -30)
        self.assertTrue(result['sustained_verified'])

    def test_more_than_a_third_no_target_cycles_cannot_engage(self):
        lock_misses = ([False] + [True] * 4) * 20  # every lock-on misses its target
        result = self.drive(responses=[True] * 3 + lock_misses, seconds=120)
        stats = result['sustained']
        self.assertFalse(stats['engaged'])
        self.assertEqual(stats['failed'][-1]['kind'], "couldn't engage")
        self.assertFalse(result['sustained_verified'])

    def test_stick_directions_follow_the_learned_quarter_turn(self):
        import play_approach
        self.assertEqual(play_approach.stick(0, -10, 0), 'L0.00/1.00')  # minimap up: stick up
        self.assertEqual(play_approach.stick(0, -10, 1), 'L1.00/0.00')  # turned: stick right

    def test_no_hp_progress_or_a_failed_press_or_the_encounter_ending_fails_the_gate(self):
        result = self.drive(hits=['miss'] * 200)  # never a hit: every cycle fails
        self.assertFalse(result['sustained']['progressed'])
        self.assertFalse(result['sustained_verified'])
        result = self.drive(responses=[True] * 4 + [False] + [True] * 400)
        self.assertEqual(result['sustained']['mismatches'], 1)
        self.assertFalse(result['sustained_verified'])
        play = dict(state='play', overlay_gone=True)
        c = self.controller([dict(state='tutorial')] * 2 + [play] * 14, [True] * 400)
        c.drive()  # 2 after-close + 3 probes x 3 captures + a lock-on; then the HUD is gone
        result = play_activity.load(self.folder)
        self.assertTrue(result['sustained']['reason'].startswith('combat state ended'))
        self.assertFalse(result['sustained_verified'])


if __name__ == '__main__':
    unittest.main()
