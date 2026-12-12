"""First Light control probe: prevent confounded stick samples and clipped releases."""
import unittest

import play


class MovementProbe(unittest.TestCase):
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
