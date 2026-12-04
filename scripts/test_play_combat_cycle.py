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
        self.controller([dict(state='tutorial')] * 2 + [play] * 600, **options).drive()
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
