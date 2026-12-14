"""Benign lift controls and synthetic group joins. No player or GPU."""
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import play_group_clock as clock
from play_group_join import Bridge, NS
import play_steps

HZ = 10_000_000


def stamp(ticks, hz=HZ):
    return dict(hz=hz, perf_ns=ticks * NS // hz, ticks_before=ticks, ticks_after=ticks)


def group(i):
    end = i * 10 * NS
    ok = 'true' if i > 1 else 'false'
    return dict(id=str(i), since_ns=end - 10 * NS, end_ns=end, trigger='submit',
                flips_lo=2 * i - 2, flips_hi=2 * i, measured='true',
                phases_before_ns=end + 10, phases_after_ns=end + 20,
                measures_before_ns=end + 30, measures_after_ns=end + 40,
                wall_before_ns=end + 50, unix_ns=1000 * NS + end + 55,
                wall_after_ns=end + 60, qpc_before_ns=end + 60,
                qpc_ticks=(100 + 10 * i) * HZ + 1, qpc_hz=HZ, qpc_after_ns=end + 140,
                structural=ok, wall_overlap=ok, adjacent=ok)


class Controls(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        self.run = play_steps.Run(self.path, Mock(pid=42), [], 10)
        self.addCleanup(self.run.events.close)

    def events(self):
        return [json.loads(s) for s in (self.path / 'steps.jsonl').read_text().splitlines()]

    def test_control_brackets_each_exchange_once_including_timeout(self):
        order = []

        def sample():
            order.append('sample')
            return stamp(len(order))

        def pipe(pid, line, timeout, sock_dir):
            self.assertEqual((pid, timeout, sock_dir), (42, 3, None))
            order.append(line)
            if line == 'release Cross':
                raise TimeoutError('miss')
            return 'ok'

        self.run.group_clock = SimpleNamespace(sample=sample)
        lines = ['press Cross~0.2', 'status', 'capture a.png', 'release Cross']
        with patch('play_control.pipe', side_effect=pipe):
            replies = [self.run.control(line, 3) for line in lines]
        self.assertEqual(replies, ['ok', 'ok', 'ok', None])
        self.assertEqual(order, [v for line in lines for v in ('sample', line, 'sample')])
        events = self.events()
        self.assertEqual([e['ctl'] for e in events], lines)
        for i, event in enumerate(events):
            self.assertEqual(event['qpc_request'], stamp(3 * i + 1))
            self.assertEqual(event['qpc_error' if i == 3 else 'qpc_reply'], stamp(3 * i + 3))
        self.assertNotIn('qpc_reply', events[-1])
        self.assertIn('Cross', self.run.pending)

    def test_disabled_and_unsupported_do_not_change_control(self):
        with patch('play_control.pipe', return_value='answer') as pipe:
            self.assertEqual(self.run.control('status'), 'answer')
            with patch('play_group_clock.sys.platform', 'unsupported'):
                self.run.enable_group_clock()
            self.assertEqual(self.run.control('status'), 'answer')
        self.assertEqual(pipe.call_count, 2)
        ordinary, unsupported = self.events()
        self.assertEqual(set(ordinary), {'ctl', 'reply', 't'})
        self.assertIn('error', unsupported['qpc_request'])
        self.assertIn('error', unsupported['qpc_reply'])

    def test_runtime_clock_origin_units_and_fractional_tick(self):
        info = SimpleNamespace(implementation='QueryPerformanceCounter()', monotonic=True,
                               adjustable=False, resolution=1 / HZ)
        clock.units(info, HZ)
        with self.assertRaises(ValueError):
            clock.units(info, HZ // 10)
        info.implementation = 'GetTickCount64()'
        with self.assertRaises(ValueError):
            clock.units(info, HZ)
        sample = stamp(1, 3)
        for n in (333333333, 333333334):
            self.assertEqual(clock.checked(dict(sample, perf_ns=n), 3), n)
        for n in (333333332, 333333335, 0):
            with self.assertRaises(ValueError):
                clock.checked(dict(sample, perf_ns=n), 3)


class Join(unittest.TestCase):
    def test_exact_integer_rounding_and_strict_interior(self):
        bridge = Bridge([group(1), group(2), group(3)])
        self.assertEqual(bridge.offset, (100 * NS - 242, 100 * NS + 242))
        self.assertFalse(bridge.interior(1, 0, 200 * NS))
        start, stop = 110 * NS - 242, 120 * NS + 40 + 242
        self.assertTrue(bridge.interior(2, start - 1, stop + 1))
        self.assertFalse(bridge.interior(2, start, stop + 1))
        self.assertFalse(bridge.interior(2, start - 1, stop))
        self.assertTrue(bridge.interior(3, 119 * NS, 131 * NS))
        fractional = dict(group(1), qpc_hz=3, qpc_ticks=331)
        self.assertEqual(Bridge([fractional]).offset,
                         (331 * NS // 3 - 10 * NS - 140 - 666666670,
                          331 * NS // 3 + 1 - 10 * NS - 60 + 666666670))

    def test_controls_missing_reversed_mismatched_or_error(self):
        bridge = Bridge([group(1), group(2)])
        event = dict(ctl='press Cross', reply='pressed Cross', qpc_request=stamp(10),
                     qpc_reply=stamp(20))
        self.assertEqual(bridge.control(event), (899, 2101))
        for change in (dict(qpc_reply=None), dict(qpc_reply=stamp(9)), dict(error='miss'),
                       dict(qpc_reply=stamp(20, HZ // 2)), dict(reply='error: failed'),
                       dict(qpc_request=dict(stamp(10), perf_ns=0))):
            with self.assertRaises(ValueError):
                bridge.control(dict(event, **change))

    def test_reject_clock_changes_and_bad_structure(self):
        for change in (dict(qpc_ticks='missing'), dict(qpc_hz=HZ + 1), dict(qpc_hz=0),
                       dict(qpc_ticks=120 * HZ + 100), dict(qpc_after_ns=0),
                       dict(structural='false'), dict(id='3'), dict(flips_lo=3),
                       dict(unix_ns=1), dict(measured='false'), dict(wall_overlap='false')):
            with self.subTest(change=change), self.assertRaises(ValueError):
                Bridge([group(1), dict(group(2), **change)])

    def test_wall_movement_needs_independent_explanation_not_a_qpc_adjustment(self):
        second = group(2)
        second.update(unix_ns=second['unix_ns'] + 5000, wall_overlap='false', adjacent='false')
        groups = [group(1), second]
        with self.assertRaisesRegex(ValueError, 'inconsistent wall'):
            Bridge(groups)
        with self.assertRaisesRegex(ValueError, 'inconsistent wall'):
            Bridge(groups, {2: (100, 200)})
        self.assertEqual(Bridge(groups, {2: (4999, 5001)}).offset,
                         Bridge([group(1), group(2)]).offset)
