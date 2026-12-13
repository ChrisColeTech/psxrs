"""First Light control probe: prevent confounded stick samples and clipped releases."""
import unittest

import play


class MovementProbe(unittest.TestCase):
    def test_watch_aims_after_dwell_then_keeps_both_booth_holds(self):
        routes = play.load_scenarios()
        booth = play.expand(routes['fl60-booth']['steps'])
        route = routes['fl60-watch']
        self.assertEqual(route['backend'], 'lift')
        self.assertTrue(route['frames'])
        steps = play.expand(route['steps'])
        dwell = booth.index(('shot dwell', 0)) + 1
        self.assertEqual(steps[:dwell], booth[:dwell])
        self.assertEqual(steps[dwell:-8], [
            ('press RLeft~0.10', 0.6), ('shot across', 3),
            ('press RUp~0.12', 0.6), ('shot higher', 3),
            ('press RLeft~0.10', 0.6), ('shot center', 5),
            ('press RUp~0.12', 0.6), ('shot lift', 5), ('shot dwell-more', 8),
            ('shot check', 3)])
        self.assertEqual(steps[-8:], booth[-8:])
        self.assertEqual(sum(s.startswith('shot ') for s, _ in steps), 32)

    def test_booth_is_speed_through_neutral_034(self):
        routes = play.load_scenarios()
        speed = play.expand(routes['fl60-speed']['steps'])
        booth = play.expand(routes['fl60-booth']['steps'])
        self.assertEqual(booth, speed[:speed.index(('key w~16', 17))])
        self.assertEqual(sum(s.startswith('shot ') for s, _ in booth), 34)
        self.assertEqual(booth[-6:], [('press LUp~12', 13), ('shot stopped', 8),
                                      ('shot prompt', 0), ('press Circle+LUp~12', 13),
                                      ('shot speed-stop', 3), ('shot neutral', 0)])

    def test_booth_selects_only_two_exact_holds(self):
        from play_fl60_legs import spans_for
        actions = [dict(ctl='press LUp~12', reply='pressed left', t=10),
                   dict(ctl='press Circle+LUp~12', reply='pressed Circle', t=33)]
        spans = spans_for('fl60-booth', actions, [(23, 24), (31, 32), (46, 47)])
        self.assertEqual(spans_for('fl60-watch', actions, []), spans)
        with self.assertRaises(ValueError):
            spans_for('fl60-watch', actions, [(20, 21)])
        self.assertEqual([(lo, hi) for _, _, lo, hi in spans], [(12, 21), (35, 44)])
        for bad in (actions[:1], actions + actions, [actions[0], dict(actions[1], ctl='press R~12')]):
            with self.assertRaises(ValueError):
                spans_for('fl60-booth', bad, [])

    def test_repeated_holds_use_distinct_acknowledgements_and_reject_capture_overlap(self):
        from play_fl60_legs import windows
        hold = dict(ctl='press Circle+LUp~28', reply='pressed Circle')
        rows = [dict(ctl='press Cross~4'), dict(ctl='press LUp~12', reply='pressed left', t=10),
                dict(hold, t=33), dict(hold, t=65)]
        spans = list(windows(rows, [(24, 25)]))
        self.assertEqual([(lo, hi) for _, _, lo, hi in spans],
                         [(12, 21), (35, 44), (47, 56), (67, 76), (79, 88)])
        with self.assertRaises(ValueError):
            list(windows(rows, [(34, 45)]))
        with self.assertRaises(ValueError):
            list(windows(rows + [dict(hold, t=96, reply='error')], []))

    def test_speed_has_capture_free_legs_bracketed_by_landmarks(self):
        routes = play.load_scenarios()
        route = routes['fl60-speed']
        self.assertEqual(route['backend'], 'lift')
        self.assertTrue(route['frames'])
        self.assertEqual(route['sheet_every'], 0)
        steps = play.expand(route['steps'])
        center = play.expand(routes['fl60-center']['steps'])
        prefix = center[:center.index(('shot settled', 0)) + 1]
        self.assertEqual(steps[:len(prefix)], prefix)
        actions = []
        for i in range(len(prefix), len(steps)):
            step, settle = steps[i]
            if step.startswith('shot '):
                continue
            action, duration = step.split('~')
            actions.append(action)
            self.assertGreaterEqual(float(duration), 12)
            self.assertGreater(settle, float(duration))
            self.assertTrue(steps[i - 1][0].startswith('shot '))
            self.assertTrue(steps[i + 1][0].startswith('shot '))
        self.assertEqual(actions[:3], ['press LUp', 'press Circle+LUp', 'key w'])
        self.assertGreaterEqual(actions.count('press Circle+LUp'), 2)
        self.assertGreaterEqual(dict(steps)['shot stopped'], 5)
        self.assertIn(('shot prompt', 0), steps)

    def test_center_preserves_flashlight_dwell_and_isolates_forward_motion(self):
        route = play.load_scenarios()['fl60-center']
        self.assertEqual(route['backend'], 'lift')
        self.assertTrue(route['frames'])
        shots, clock, sticks = [], 0, []
        for step, settle in play.expand(route['steps']):
            verb, arg = step.split(' ', 1)
            if verb == 'wait':
                clock += float(arg)
            elif verb == 'shot':
                shots.append((arg, clock))
            elif arg.startswith(('L', 'R')):
                stick, duration = arg.split('~')
                sticks.append((stick, clock, clock + float(duration)))
            clock += settle
        self.assertEqual(shots[18][0], 'higher')
        self.assertGreaterEqual(shots[19][1] - shots[18][1], 3)
        self.assertEqual(shots[29][0], 'settled')
        self.assertEqual([name for name, _, _ in sticks if name.startswith('L')], ['LUp'])
        name, start, end = sticks[-1]
        self.assertEqual(name, 'LUp')
        self.assertAlmostEqual(end - start, 12)
        self.assertGreaterEqual(start, shots[29][1])
        self.assertTrue(all(start < t < end for _, t in shots[30:33]))
        self.assertGreater(shots[33][1], end)
        self.assertLess(clock, route['seconds'])

    def test_translation_has_neutral_and_camera_controls_and_an_isolated_reversal(self):
        route = play.load_scenarios()['fl60-control']
        self.assertEqual(route['backend'], 'lift')
        self.assertTrue(route['frames'])
        steps = play.expand(route['steps'])
        start = steps.index(('shot neutral-start', 0))
        clock, shots, inputs = 0, {}, []
        for step, settle in steps[start:]:
            verb, value = step.split(' ', 1)
            if verb == 'shot':
                shots[value] = clock
            elif verb == 'wait':
                clock += float(value)
            else:
                control, seconds = value.split('~')
                if inputs:
                    self.assertGreater(clock, inputs[-1][2], 'input before previous release')
                inputs.append((control, clock, clock + float(seconds)))
            clock += settle
        self.assertGreaterEqual(shots['neutral-end'] - shots['neutral-start'], 5)
        self.assertGreaterEqual(inputs[0][1], shots['neutral-end'])
        self.assertEqual([name for name, _, _ in inputs[:5]],
                         ['RRight', 'RLeft', 'LUp', 'LDown', 'w'])
        for (_, begin, end), name in zip(inputs[2:5], ('forward', 'back', 'keyboard')):
            self.assertLessEqual(shots['before-' + name], begin)
            self.assertTrue(begin < shots['during-' + name] < end)
            self.assertGreater(shots['after-' + name], end)
