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
    responses = {name: dict(region=MOVE_BOX, min_change=change.get(name, 20))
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

    def test_manifest_absent_unreviewed_incomplete_or_weak_is_never_ready(self):
        self.assertIsNone(play_combat.load(self.folder / 'none.json'))
        path, data = manifest(self.folder)
        for broken in (dict(data, reviewed=False), dict(data, hud={}),
                       dict(data, responses={'move': data['responses']['move']})):
            path.write_text(json.dumps(broken), encoding='utf-8')
            with self.subTest(keys=sorted(broken)), self.assertRaises(ValueError), \
                    mock.patch('play_png.decode', return_value=frame()):
                play_combat.load(path)
        with self.assertRaises(ValueError):
            self.load(move=8)

    def test_hud_gates_state_and_only_a_localized_change_is_a_response(self):
        combat = play_combat.Combat(self.load())
        rows = {}
        for name, picture, gone in (('a', frame(move=0), True), ('b', frame(move=120), True),
                                    ('c', frame(move=5), True), ('d', frame(False, 120), True),
                                    ('e', frame(move=120), False)):
            rows[name] = dict(combat.observe(picture, name, gone), capture=name)
        self.assertEqual([rows[n]['state'] for n in 'abcde'],
                         ['play', 'play', 'play', 'unknown', 'unknown'])
        self.assertTrue(combat.response('move_left', rows['a'], rows['b']))
        self.assertFalse(combat.response('camera', rows['a'], rows['c']))  # under min_change
        self.assertFalse(combat.response('attack', rows['a'], rows['d']))  # HUD lost after
        self.assertIsNone(combat.response('enemy', rows['a'], rows['b']))  # optional, absent

    def test_preflight_refuses_strict_combat_without_its_manifest(self):
        scenario = dict(steps=[], controlled=dict(
            kind='neptunia', tutorial_reference=str(self.folder / 'tutorial.png'),
            combat_references=str(self.folder / 'neptunia-combat.json')))
        with self.assertRaisesRegex(ValueError, 'missing reference|reviewed manifest'):
            play_preflight.references(scenario)


class Observer:
    """States and responses from scripted lists; `ready` follows the state."""
    def __init__(self, states, responses):
        self.states, self.responses = iter(states), iter(responses)
    def observe(self, path): return dict(next(self.states, dict(state='unknown')))
    def ready(self, kind, row): return row['state'] == 'play'
    def response(self, kind, before, after):
        return None if kind == 'enemy' else next(self.responses, False)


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

    def test_a_missing_response_or_the_encounter_ending_fails_the_sustained_gate(self):
        play = dict(state='play', overlay_gone=True)
        c = self.controller([dict(state='tutorial')] * 2 + [play] * 400,
                            [True] * 6 + [False] + [True] * 400)
        c.drive()
        self.assertEqual(play_activity.load(self.folder)['sustained']['mismatches'], 1)
        self.assertFalse(play_activity.load(self.folder)['sustained_verified'])
        c = self.controller([dict(state='tutorial')] * 2 + [play] * 12, [True] * 400)
        c.drive()
        result = play_activity.load(self.folder)
        self.assertTrue(result['sustained']['reason'].startswith('combat state ended'))
        self.assertFalse(result['sustained_verified'])


if __name__ == '__main__':
    unittest.main()
