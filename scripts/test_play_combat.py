"""C2 strict combat checkpoints (HUD mask, camera, minimap, HP bar): synthetic images only."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_combat
import play_preflight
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

    def test_the_locked_hp_bar_is_found_by_its_chevron_and_a_hit_beats_its_baseline(self):
        def locked(hp, chevron=True, scenery=False):
            def pixels(x, y):
                if x / 1920 < 0.2 and y / 1080 >= 0.7:  # the HUD panel of `frame`
                    return (200, 40, 40) if (x // 8) % 2 else (20, 20, 20)
                if 396 <= y <= 406 and 680 <= x < 680 + 197 * hp:
                    return (230, 40, 50)
                if scenery and 300 <= y <= 304 and 100 <= x < 300:
                    return (230, 40, 50)  # a red banner with no chevron under it
                if chevron and 440 <= y <= 460 and 770 <= x <= 790:
                    return (250, 235, 170)
                return (60, 60, 60)
            return image(pixels)
        path, data = manifest(self.folder)
        data['responses']['attack'] = dict(
            type='hpbar', rows=[100, 800], shortest=12, full_width=197,
            chevron_below=[20, 75, 25], chevron_pixels=6, min_drop=0.03, margin=0.02)
        path.write_text(json.dumps(data), encoding='utf-8')
        with mock.patch('play_png.decode', return_value=frame()):
            combat = play_combat.Combat(play_combat.load(path))
        rows = {name: dict(combat.observe(picture, name, True), capture=name)
                for name, picture in (('full', locked(1.0, scenery=True)), ('hit', locked(0.6)),
                                      ('less', locked(0.55)), ('none', locked(0.6, False)))}
        hit = combat.measure('attack', rows['full'], rows['full'], rows['hit'])
        self.assertEqual((hit['change'], hit['passed']), (0.396, True))
        drift = combat.measure('attack', rows['full'], rows['hit'], rows['less'])
        self.assertFalse(drift['passed'])  # 0.05 drop after a 0.4 drop with no input
        self.assertTrue(combat.measure('lock_on', rows['none'], rows['none'],
                                       rows['full'])['passed'])
        self.assertFalse(combat.measure('lock_on', rows['full'], rows['full'],
                                        rows['none'])['passed'])  # no chevron: no bar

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


if __name__ == '__main__':
    unittest.main()
