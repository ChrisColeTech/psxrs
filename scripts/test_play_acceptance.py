"""docs/09 §7.3/§7.4 acceptance fields from a synthetic lift run folder (C3)."""
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_acceptance
import play_frames

DEVICE = ('lift progress audio device %d: 300 buffers, 0 underruns (%d since open), queue '
          'depth max 3 mean 2.00, drift %s (interval -1.0 ms to 13.0 ms)')
OUT = '\n'.join([
    'lift progress 1000 ms: 5 imports answered in 1000 ms; most: x',
    'lift progress graphics: 590 submits (590 of them PS5 command buffers) took 8582 ms and '
    '590 flips 3 ms in 10000 ms; 590 frame times: least 1.0 ms, median 17.0 ms, 95% 18.0 ms, '
    'most 20.0 ms',
    'lift progress watch check: 900 texture uses; 0 unknown, 3 with nothing to compare, '
    'changed 0 (same bytes 0, different 0), unchanged 897 (skipped 897; checked: same bytes '
    '0, different 0 = disagreements)',
    DEVICE % (1, 0, '12.5 ms'), DEVICE % (2, 2, 'unknown'),
    'lift progress 20000 ms: 5 imports answered in 1000 ms; most: x',
    DEVICE % (1, 0, '-80.0 ms'),
    'draw survey: not supported yet: a refused draw', ''])


class Acceptance(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        (self.folder / 'player.out.txt').write_text(OUT, encoding='utf-8')
        (self.folder / 'result.json').write_text(json.dumps(dict(
            spawned_unix=1000.0, route_result=dict(verdict='passed', stage='setup'))))
        lines = ['#start_unix_ms=1000000', '#end_ms,interval_ms,flip_ms,submits,submit_ms']
        end = 0.0
        for _ in range(3000):  # 50 s at 60 fps, then a 2 s gap is never a frame
            end += 1000 / 60
            lines.append('%.3f,%.3f,1.0,1,9.0' % (end, 1000 / 60))
        (self.folder / 'frames.csv').write_text('\n'.join(lines) + '\n', encoding='utf-8')
        (self.folder / 'steps.jsonl').write_text(
            '{"t": 2, "ctl": "press Left~0.15"}\n{"t": 3, "ctl": "press Up~0.15"}\n'
            '{"t": 4, "ctl": "press Left~0.15"}\n{"t": 4, "load": 9}\n', encoding='utf-8')
        captures = self.folder / 'game' / 'captures'
        captures.mkdir(parents=True)
        header = lambda w, h: (b'\x89PNG\r\n\x1a\n' + struct.pack('>I', 13) + b'IHDR' +
                               struct.pack('>II', w, h))
        (captures / '000-title.png').write_bytes(header(1280, 720))  # the player's own page
        for name in ('001-watch.png', '002-watch.png'):
            (captures / name).write_bytes(header(1920, 1080))

    def build(self, activity=None):
        meta = dict(backend='lift', gpu='00000000:04:00.0', window=[0, 50])
        return play_acceptance.build(self.folder, meta, json.loads(
            (self.folder / 'result.json').read_text()), activity, runtime_faults=[1])

    def test_every_section_7_3_label_is_present_and_read_from_its_source(self):
        found = self.build()
        for key in ('backend', 'frame_source', 'dimensions', 'present_mode', 'route_state',
                    'controls_used', 'accepted_presents', 'guest_flips', 'errors',
                    'skipped_draws', 'cache_hit_skipped_reads', 'cpu_load', 'device_bus'):
            self.assertIn(key, found)
        self.assertEqual(found['dimensions'], [1920, 1080])
        self.assertEqual(found['controls_used'], dict(Left=2, Up=1))
        self.assertEqual((found['submits'], found['ps5_command_buffers']), (590, 590))
        self.assertEqual(found['cache_hit_skipped_reads'], 897)
        self.assertEqual(found['skipped_draws'], 1)
        self.assertEqual(found['route_state'], 'passed at setup')
        self.assertEqual(found['window_kind'], 'diagnostic scenario window')
        self.assertIn('not logged', found['present_mode'])
        self.assertTrue(play_acceptance.markdown(found))

    def test_audio_needs_zero_underruns_since_open_and_drift_within_50_ms(self):
        devices = self.build()['audio']
        self.assertFalse(devices['verdict'])  # device 1 drifted -80 ms, device 2 underran
        self.assertEqual(sorted(devices['failing_devices']), ['1', '2'])
        good = dict(t=1, underruns_total=0, depth_max=3, drift_ms=-49.0)
        self.assertTrue(play_acceptance.audio_verdict({'1': good})['verdict'])
        self.assertIsNone(play_acceptance.audio_verdict({})['verdict'])

    def test_verified_intervals_select_frames_and_rolling_never_spans_a_gap(self):
        found = self.build(dict(verified_active=[[0, 20], [25, 50]]))
        self.assertEqual(found['window_kind'], 'verified active')
        whole = play_frames.measure(self.folder, [[0, 50]])
        self.assertLess(found['guest_flips'], whole['frames'])
        self.assertIsNone(found['per_frame']['rolling_60s_min_fps'])  # neither part is 60 s
        self.assertAlmostEqual(found['per_frame']['fps'], 60, places=1)


if __name__ == '__main__':
    unittest.main()
