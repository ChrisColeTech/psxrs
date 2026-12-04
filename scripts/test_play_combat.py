"""C2 strict combat checkpoints and proved sustained cycles: synthetic images and fakes only."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_activity
import play_combat
import play_controls
import play_preflight
import play_sustain
from test_play_controls import Run
from test_play_observation import image

HUD_BOX, MOVE_BOX = [0.0, 0.7, 0.2, 0.3], [0.4, 0.3, 0.2, 0.3]


def frame(hud=True, move=0):
    """HUD panel striped when present; the move region's brightness set by `move`."""
    def pixels(x, y):
        fx, fy = x / 1920, y / 1080
        if fx < 0.2 and fy >= 0.7:
            return (200, 40, 40) if hud and (x // 8) % 2 else (20, 20, 20)
        if 0.4 <= fx < 0.6 and 0.3 <= fy < 0.6:
            return (move, move, move)
        return (60, 60, 60)
    return image(pixels)


def manifest(folder, **change):
    responses = {name: dict(region=MOVE_BOX, min_change=change.get(name, 20),
                            margin=change.get('margin', 10))
                 for name in ('move', 'camera', 'attack')}
    data = dict(reviewed=True, responses=responses,
                hud=dict(portrait=dict(file='hud.png', region=HUD_BOX, limit=3)))
    path = folder / 'neptunia-combat.json'
    path.write_text(json.dumps(data), encoding='utf-8')
    return path, data


class Checkpoints(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)

    def load(self, **change):
        path, _ = manifest(self.folder, **change)
        with mock.patch('play_png.decode', return_value=frame()):
            return play_combat.load(path)

    def test_a_masked_hud_check_ignores_the_world_behind_its_glyphs(self):
        # Glyph pixels white; the see-through panel between them follows the world (`move`).
        def text(world, glyphs=True):
            def pixels(x, y):
                if x / 1920 < 0.2 and y / 1080 >= 0.7:
                    return (240, 240, 240) if glyphs and (x // 8) % 2 else (world,) * 3
                return (60, 60, 60)
            return image(pixels)
        path, data = manifest(self.folder)
        data['hud']['portrait']['mask'] = 190
        path.write_text(json.dumps(data), encoding='utf-8')
        with mock.patch('play_png.decode', return_value=text(20)):
            combat = play_combat.Combat(play_combat.load(path))
        self.assertTrue(combat.observe(text(150), 'a', True)['hud']['portrait'])
        self.assertFalse(combat.observe(text(150, glyphs=False), 'b', True)['hud']['portrait'])
        data['hud']['portrait']['mask'] = 250  # no reference pixel that bright: refused
        path.write_text(json.dumps(data), encoding='utf-8')
        with mock.patch('play_png.decode', return_value=text(20)), self.assertRaises(ValueError):
            play_combat.load(path)

    def test_minimap_movement_is_dot_displacement_beating_its_baseline(self):
        def dots(dx=0, present=True):
            def pixels(x, y):
                if x / 1920 < 0.2 and y / 1080 >= 0.7:  # the HUD panel of `frame`
                    return (200, 40, 40) if (x // 8) % 2 else (20, 20, 20)
                for ox, oy in ((40, 10), (-30, 50)):  # two enemy dots around the arrow
                    if present and abs(x - (1755 + ox + dx)) < 6 and abs(y - (169 + oy)) < 6:
                        return (240, 110, 50)
                return (60, 60, 60)
            return image(pixels)
        path, data = manifest(self.folder)
        data['responses']['move'] = dict(type='minimap', centre=[1755, 169], radius=105,
                                         min_change=15, margin=5)
        path.write_text(json.dumps(data), encoding='utf-8')
        with mock.patch('play_png.decode', return_value=frame()):
            combat = play_combat.Combat(play_combat.load(path))
        rows = {name: dict(combat.observe(picture, name, True), capture=name) for name, picture
                in (('a', dots()), ('b', dots()), ('c', dots(20)), ('d', dots(4)),
                    ('e', dots(present=False)), ('f', dots(12)), ('g', dots(15)))}
        self.assertTrue(combat.measure('move_left', rows['a'], rows['b'], rows['c'])['passed'])
        self.assertFalse(combat.measure('move_left', rows['a'], rows['b'], rows['d'])['passed'])
        # The dots drifted 12 without input; a 15 move reaches min_change but not 12 + margin.
        moving = combat.measure('move_right', rows['f'], rows['b'], rows['g'])
        self.assertEqual((moving['baseline'] >= 12, moving['passed']), (True, False))
        empty = combat.measure('move_left', rows['a'], rows['b'], rows['e'])
        self.assertEqual((empty['passed'], empty['why'][:7]), (False, 'nothing'))

    def test_manifest_absent_unreviewed_incomplete_or_weak_is_never_ready(self):
        self.assertIsNone(play_combat.load(self.folder / 'none.json'))
        path, data = manifest(self.folder)
        for broken in (dict(data, reviewed=False), dict(data, hud={}),
                       dict(data, responses={'move': data['responses']['move']})):
            path.write_text(json.dumps(broken), encoding='utf-8')
            with self.subTest(keys=sorted(broken)), self.assertRaises(ValueError), \
                    mock.patch('play_png.decode', return_value=frame()):
                play_combat.load(path)
        for weak in (dict(move=8), dict(margin=0)):
            with self.subTest(weak=weak), self.assertRaises(ValueError):
                self.load(**weak)

    def test_hud_gates_state_and_a_response_must_beat_its_no_input_baseline(self):
        combat = play_combat.Combat(self.load())
        rows = {}
        for name, picture, gone in (('a', frame(move=0), True), ('b', frame(move=120), True),
                                    ('c', frame(move=5), True), ('d', frame(False, 120), True),
                                    ('e', frame(move=120), False), ('f', frame(move=115), True),
                                    ('g', frame(move=0), True)):
            rows[name] = dict(combat.observe(picture, name, gone), capture=name)
        self.assertEqual([rows[n]['state'] for n in 'abcdefg'],
                         ['play', 'play', 'play', 'unknown', 'unknown', 'play', 'play'])
        quiet = combat.measure('move_left', rows['a'], rows['g'], rows['b'])  # still, then moved
        self.assertTrue(quiet['passed'])
        self.assertEqual((quiet['baseline'], quiet['margin']), (0.0, 10.0))
        self.assertGreater(quiet['change'], quiet['baseline'] + quiet['margin'])
        busy = combat.measure('move_left', rows['f'], rows['a'], rows['b'])  # it moved anyway
        self.assertFalse(busy['passed'])  # the change does not beat the baseline by the margin
        self.assertFalse(combat.measure('camera', rows['a'], rows['g'], rows['c'])['passed'])
        self.assertFalse(combat.measure('attack', rows['a'], rows['g'], rows['d'])['passed'])
        self.assertIsNone(combat.measure('enemy', rows['a'], rows['g'], rows['b']))
        with self.assertRaises(ValueError):
            combat.response('move_left', rows['a'], rows['b'])  # never without a baseline

    def test_preflight_refuses_strict_combat_without_its_manifest(self):
        scenario = dict(steps=[], controlled=dict(
            kind='neptunia', tutorial_reference=str(self.folder / 'tutorial.png'),
            combat_references=str(self.folder / 'neptunia-combat.json')))
        with self.assertRaisesRegex(ValueError, 'missing reference|reviewed manifest'):
            play_preflight.references(scenario)


class Observer:
    """States from a scripted list; its combat checker's measures from another."""
    def __init__(self, states, responses):
        self.states, self.responses, self.combat = iter(states), iter(responses), self
    def observe(self, path): return dict(next(self.states, dict(state='unknown')))
    def ready(self, kind, row): return row['state'] == 'play'
    def measure(self, kind, base, before, after):
        passed = next(self.responses, False)
        return dict(kind=kind, change=30 if passed else 12, baseline=5, min_change=20,
                    margin=10, passed=passed)


class StrictCycles(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)

    def controller(self, states, responses):
        spec = dict(kind='neptunia', sustain=30)
        return play_controls.Controller(Run(self.folder), spec, Observer(states, responses))

    def test_every_cycle_action_is_proved_and_the_budget_passes_the_gate(self):
        play = dict(state='play', overlay_gone=True)
        c = self.controller([dict(state='tutorial')] * 2 + [play] * 400, [True] * 400)
        c.drive()
        result = play_activity.load(self.folder)
        self.assertEqual(result['sustained']['reason'], 'sustained budget completed')
        self.assertGreaterEqual(result['sustained']['cycles'], 1)
        self.assertEqual(result['sustained']['mismatches'], 0)
        self.assertTrue(result['sustained_verified'])
        self.assertTrue(result['input_response_verified'])
        proved = [a for a in result['actions'] if a['kind'] != 'close']
        self.assertTrue(all(a['measured']['baseline'] == 5 for a in proved))
        table = '\n'.join(play_activity.markdown(result, dict(rows=[], flips=0, seconds=0,
                                                              fps=None, faults=[],
                                                              frame_source='-',
                                                              accepted_presents='-',
                                                              ps5_submit_counters='-')))
        self.assertIn('| 30 / 5 (20, 10) |', table)  # each response beside its baseline

    def test_a_missing_response_or_the_encounter_ending_fails_the_sustained_gate(self):
        play = dict(state='play', overlay_gone=True)
        c = self.controller([dict(state='tutorial')] * 2 + [play] * 400,
                            [True] * 6 + [False] + [True] * 400)
        c.drive()
        self.assertEqual(play_activity.load(self.folder)['sustained']['mismatches'], 1)
        self.assertFalse(play_activity.load(self.folder)['sustained_verified'])
        # 2 after-close + 4 probes x 3 captures + one cycle action (3) + the next base: then
        # the HUD is gone, so the cycle stops before its input.
        c = self.controller([dict(state='tutorial')] * 2 + [play] * 18, [True] * 400)
        c.drive()
        result = play_activity.load(self.folder)
        self.assertTrue(result['sustained']['reason'].startswith('combat state ended'))
        self.assertFalse(result['sustained_verified'])


if __name__ == '__main__':
    unittest.main()
