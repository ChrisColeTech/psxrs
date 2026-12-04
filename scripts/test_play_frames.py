"""Frame rows, their window statistics and sustained observation pulses: synthetic data only."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_activity
import play_controls
import play_frames
import play_sustain
from test_play_controls import Run
from test_play_observation import Observer, TUTORIAL, WORLD


def rows_file(folder, intervals, start_ms=1_000_000, first_end=1000.0, submits=2, submit=3.0):
    lines = ['#start_unix_ms=%d' % start_ms, '#end_ms,interval_ms,flip_ms,submits,submit_ms',
             '%.3f,,1.000,%d,%.3f' % (first_end, submits, submit)]
    end = first_end
    for interval in intervals:
        end += interval
        lines.append('%.3f,%.3f,1.000,%d,%.3f' % (end, interval, submits, submit))
    (folder / 'frames.csv').write_text('\n'.join(lines) + '\n', encoding='utf-8')


class Frames(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name)

    def write_result(self, spawned):
        (self.folder / 'result.json').write_text(json.dumps(dict(spawned_unix=spawned)),
                                                 encoding='utf-8')

    def test_steady_60_passes_every_gate(self):
        rows = [dict(end=i / 60, interval=1000 / 60, flip=1.0, submits=1, submit=2.0)
                for i in range(1, 60 * 70)]
        found = play_frames.stats(rows)
        self.assertAlmostEqual(found['fps'], 60, places=2)
        self.assertAlmostEqual(found['rolling_60s_min_fps'], 60, delta=0.05)
        self.assertTrue(all(found['gate'].values()), found['gate'])

    def test_percentiles_long_frames_stalls_and_short_window(self):
        intervals = [16.0] * 95 + [40.0] * 4 + [150.0]
        rows = [dict(end=i * 0.02, interval=value, flip=0.5, submits=3, submit=4.0)
                for i, value in enumerate(intervals)]
        found = play_frames.stats(rows)
        self.assertEqual((found['median'], found['p95'], found['p99']), (16.0, 16.0, 40.0))
        self.assertEqual(found['most'], 150.0)
        self.assertEqual(found['long_share'], 5.0)
        self.assertEqual((found['stalls'], found['stall_ms']), (1, [150.0]))
        self.assertIsNone(found['rolling_60s_min_fps'])  # 100 frames < 60 s: no rolling verdict.
        self.assertFalse(found['gate']['rolling_60s'])
        self.assertFalse(found['gate']['stalls'])
        self.assertEqual(found['submits_per_frame'], 3)

    def test_rolling_finds_the_slowest_minute(self):
        ends, t = [], 0.0
        for second in range(180):  # 60 fps, but 30 fps during seconds 60..119
            step = 1 / 30 if 60 <= second < 120 else 1 / 60
            for _ in range(round(1 / step)):
                t += step
                ends.append(t)
        self.assertAlmostEqual(play_frames.rolling(ends), 30, delta=0.1)

    def test_rows_are_aligned_to_harness_seconds_and_selected_whole(self):
        rows_file(self.folder, [10.0] * 30, start_ms=1_000_500, first_end=0.0)
        self.write_result(1000.0)  # rows' time 0 is harness second 0.5
        start, rows = play_frames.read(self.folder / 'frames.csv')
        offset = play_frames.shift(self.folder, start)
        self.assertAlmostEqual(offset, 0.5)
        chosen = play_frames.select(rows, 0.5, 0.6, offset)  # ends 0.51..0.60: ten intervals
        self.assertEqual(len(chosen), 10)
        self.assertIsNone(rows[0]['interval'])

    def test_fps_away_from_captures_leaves_out_frames_near_a_capture(self):
        rows = [dict(end=i / 50, interval=20.0, flip=1.0, submits=0, submit=0.0)
                for i in range(1, 501)]  # 10 s at 50 fps
        rows[250]['interval'] = 120.0  # the stall a capture at 5.0 s caused
        kept = play_frames.away(rows, 0.0, [(5.0, 5.1)])
        self.assertFalse(any(row['interval'] == 120.0 for row in kept))
        self.assertEqual(len(kept), 500 - 106)  # 4.0 s .. 6.1 s left out
        self.assertAlmostEqual(play_frames.stats(kept)['fps'], 50.0, places=3)

    def test_unaligned_rows_are_refused(self):
        rows_file(self.folder, [16.0] * 3)
        self.write_result(None)
        with self.assertRaises(ValueError):
            play_frames.summary(self.folder, 0, 100)

    def test_summary_includes_presents_and_load(self):
        rows_file(self.folder, [20.0] * 100, start_ms=1_000_000, first_end=0.0)
        self.write_result(1000.0)
        game = self.folder / 'game'
        game.mkdir()
        (game / 'metrics-1.csv').write_text(
            '#backend=lift\n#seconds,frames,fps,cpu_percent\n'
            '0.5,0,0,10\n1.0,25,50,20\n2.0,75,50,30\n3.0,99,50,40\n', encoding='utf-8')
        (self.folder / 'steps.jsonl').write_text(
            '{"t": 1.0, "load": 12}\n{"t": 1.5, "load": 18}\n{"t": 9, "load": 99}\n',
            encoding='utf-8')
        found = json.loads(play_frames.summary(self.folder, 0, 2))
        self.assertEqual(found['frames'], 100)
        self.assertEqual(found['presents']['shown'], 75)
        self.assertEqual(found['presents']['process_cpu_percent'], 20.0)
        self.assertEqual(found['machine_load'], dict(mean=15.0, low=12, high=18))


class Sustain(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name)

    def controller(self, rows, sustain=30):
        spec = dict(kind='neptunia', mode='observation', sustain=sustain)
        return play_controls.Controller(Run(self.folder), spec, Observer(rows))

    def test_bounded_cycles_stay_observation_only_and_release_everything(self):
        c = self.controller([TUTORIAL] * 2 + [WORLD] * 40)
        c.drive()
        cycle = [names for _, names, _ in play_sustain.CYCLE]
        presses = [cmd.split()[1].split('~')[0] for cmd in c.run.commands
                   if cmd.startswith('press')]
        releases = [cmd.split()[1] for cmd in c.run.commands if cmd.startswith('release')]
        self.assertEqual(presses, releases)
        self.assertEqual(presses[5:5 + len(cycle)], cycle)
        noted = [event['sustain'] for event in c.run.events if 'sustain' in event]
        self.assertEqual(noted[0]['reason'], 'sustain completed')
        self.assertGreaterEqual(noted[0]['cycles'], 2)
        result = play_activity.load(self.folder)
        self.assertEqual(result['verified_active'], [])
        self.assertFalse(result['sustained_verified'])
        self.assertTrue(all(a['observed'] is None for a in result['actions']))

    def test_one_slow_status_is_retried_but_silence_is_still_inconclusive(self):
        c = self.controller([WORLD])
        answers = iter([True, False])  # first check muted, second answers
        def check(): c.run.mute = next(answers, True)
        c.run.check = check
        self.assertEqual(c.snapshot('x')['capture'][-5:], 'x.png')
        c.run.check = lambda: setattr(c.run, 'mute', True)
        with self.assertRaises(play_controls.Inconclusive):
            c.snapshot('y')

    def test_calibration_captures_a_no_input_interval_before_every_action(self):
        spec = dict(kind='neptunia', mode='observation', sustain=60, calibration=True)
        c = play_controls.Controller(Run(self.folder), spec,
                                     Observer([TUTORIAL] * 2 + [WORLD] * 400))
        c.drive()
        sustained = [a for a in play_activity.load(self.folder)['actions']
                     if a['kind'].startswith('sustain-')]
        self.assertGreaterEqual(len(sustained), len(play_sustain.CYCLE))
        for action in sustained:
            self.assertIn('calib-base', action['base'])
            self.assertIn('calib-before', action['before'])
            self.assertIn('calib-after', action['after'])
            self.assertIsNone(action['observed'])  # observation only: nothing judged

    def test_a_scenario_cycle_replaces_the_default_and_bad_holds_are_refused(self):
        spec = dict(kind='neptunia', mode='observation', sustain=30, calibration=True,
                    cycle=[['lock_on', 'L2', 0.3], ['attack', 'Square', 0.3]])
        c = play_controls.Controller(Run(self.folder), spec,
                                     Observer([TUTORIAL] * 2 + [WORLD] * 400))
        c.drive()
        kinds = {a['kind'] for a in play_activity.load(self.folder)['actions']
                 if a['kind'].startswith('sustain-')}
        self.assertEqual(kinds, {'sustain-lock_on', 'sustain-attack'})
        with self.assertRaises(ValueError):
            play_sustain.cycle(dict(cycle=[['attack', 'Square', 5]]))

    def test_a_failed_guard_stops_sustaining_without_input(self):
        loading = dict(WORLD, world_candidate=False)
        c = self.controller([TUTORIAL] * 2 + [WORLD] * 10 + [loading])
        c.drive()
        noted = [event['sustain'] for event in c.run.events if 'sustain' in event]
        self.assertEqual((noted[0]['cycles'], noted[0]['reason'][:15]), (0, 'sustain stopped'))
        self.assertEqual(len([cmd for cmd in c.run.commands if cmd.startswith('press')]), 5)


if __name__ == '__main__':
    unittest.main()
