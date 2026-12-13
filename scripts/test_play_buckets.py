"""A progress stamp can precede its counters by several seconds."""
import unittest

import play_buckets


def group(end):
    return ['lift progress 8000 ms: import',
            'lift progress graphics: 4 submits took 1 ms and 2 flips 3 ms in 10000 ms; '
            '2 frame times: least 1 ms, median 2 ms',
            'lift progress renderer: 6 draws 9 ms, 6 looks 4 ms, 6 reads 3 ms, 6 binds 1 ms, '
            '1 bind-waits 5 ms, 6 programs 2 ms, 2 batch-waits 4 ms',
            'lift progress measured times: 4 submits 16.0 ms = timers 6.0 ms',
            'lift progress measured timers, each without those inside it: 8 dispatches 6.0 ms',
            f'lift progress measured lift progress draw path inclusive wall unix_ms {end}: data',
            'lift progress measured bind drains: 1 a dispatch (6 draws, 5.1 ms)']


class Buckets(unittest.TestCase):
    def test_only_whole_graphics_buckets_on_the_harness_clock(self):
        lines = group(111000) + group(121000) + group(131000)
        rows = list(play_buckets.buckets(lines, 100, 2, 30))
        self.assertEqual(len(rows), 1)
        row = rows[0]
        self.assertEqual((row['start'], row['end']), (11, 21))
        self.assertEqual((row['draws'], row['dispatches']), (3, 4))
        self.assertEqual(row['command_ms'], 8)
        self.assertEqual(row['dispatch_ms'], 3)
        self.assertEqual(row['bind_wait_ms'], 2.5)
        self.assertEqual(row['dispatch_drain_ms'], 2.55)

    def test_missing_clock_or_timer_cannot_borrow_from_next_group(self):
        for omitted in (1, 2, 3, 4, 5):
            broken = group(111000)
            del broken[omitted]
            rows = list(play_buckets.buckets(broken + group(121000), 100, 0, 30))
            self.assertEqual([row['end'] for row in rows], [21])

    def test_truncated_graphics_header_cannot_pair_previous_counts_with_new_clock(self):
        broken = group(111000)[:5] + ['lift progress graphics: 4 submits...']
        broken.extend(group(121000)[5:])
        self.assertEqual(list(play_buckets.buckets(broken, 100, 0, 30)), [])
