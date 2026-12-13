"""No guest or GPU: replay completed wave work on the harness clock."""
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import play_lift
import play_fl60_legs
import play_result
import play_supervise

START = 1797125165517


class Discovery(unittest.TestCase):
    def setUp(self):
        tmp = self.enterContext(tempfile.TemporaryDirectory())
        self.run = Mock(folder=Path(tmp))
        self.run.now.return_value = 0
        self.run.process.poll.return_value = None
        self.pipe = self.enterContext(patch('play_control.pipe', return_value='quitting'))
        self.path = Path(tmp) / 'player.out.txt'
        self.path.touch()
        self.guard = play_supervise.Discovery(self.run, START / 1000)
        self.guard.status('frame 1\naccepted_presents 1', 1)

    def append(self, line):
        with self.path.open('ab') as stream:
            stream.write(line)

    def event(self, t):
        return (b'in the frame: wave pipeline created at its dispatch at unix ms %d, 183.1 ms\n'
                % (START + round(t * 1000)))

    def test_warm2_after_last_present_strict_trips_discovery_tracks_work(self):
        strict = play_supervise.Guard(self.run)
        strict.status('frame 1\naccepted_presents 1', 1)
        # Actual warm2 timestamps and durations following status at 385.95, shifted to t=1.
        for stamp, ms in [(1797125552187, 784.4), (1797125552225, 36.6),
                          (1797125552322, 95.6), (1797125552361, 37.9),
                          (1797125552430, 67.6), (1797125552905, 457.4),
                          (1797125553365, 454.7), (1797125553858, 473.6),
                          (1797125554037, 173.2), (1797125554649, 590.6),
                          (1797125554758, 106.1), (1797125555224, 449.8),
                          (1797125555437, 78.6)]:
            self.append(b'in the frame: wave pipeline created at its dispatch at unix ms '
                        b'%d, %.1f ms\r\n' % (stamp - 384950, ms))
            now = (stamp - START - 384950) / 1000 + .03
            self.guard.check(now)
            strict.check(now)
        strict.check(5.11)
        self.assertTrue(strict.reason)
        self.guard.status('frame 2\naccepted_presents 1', 5.11)
        self.assertIsNone(self.guard.reason)
        self.guard.check(8.98)
        self.assertTrue(self.guard.reason)

    def test_no_stale_future_partial_duplicate_or_unrelated_heartbeat(self):
        self.append(self.event(2))
        self.guard.check(2.1)
        self.append(self.event(2) + self.event(3) + self.event(5.5) +
                    b'prefix ' + self.event(4.2) + self.event(4.3).replace(b'wave', b'draw') +
                    self.event(4.4)[:-1])
        self.guard.check(4.5)
        self.guard.check(5)
        self.assertTrue(self.guard.reason)

    def test_no_resurrection_and_no_reuse_across_present(self):
        self.append(self.event(2) + self.event(2.1))
        self.guard.check(2.2)
        self.guard.status('frame 2\naccepted_presents 2', 3)
        self.append(self.event(6.8) + self.event(6.9))
        self.guard.check(7.1)
        self.assertTrue(self.guard.reason)

    def test_cap_even_with_continuous_fresh_work(self):
        for second in range(2, 32):
            self.append(self.event(second - .1))
            self.guard.check(second)
            if second < 31:
                self.assertIsNone(self.guard.reason)
        self.assertTrue(self.guard.reason)

    def test_fatal_during_burst(self):
        self.append(self.event(2) + self.event(2.1) + b'VK_ERROR_DEVICE_LOST')
        self.guard.check(2.2)
        self.assertIn('VK_ERROR', self.guard.reason)

    def test_bad_status_during_burst(self):
        self.append(self.event(2) + self.event(2.1))
        self.guard.check(2.2)
        self.guard.status('', 2.3)
        self.assertIn('status', self.guard.reason)

    def test_discovery_is_supervised_windows_harness_only(self):
        with patch.dict(os.environ, {'PSXRS_FL60_CACHE_DISCOVERY': '1'}, clear=True), \
                patch('play_supervise.WINDOWS', True):
            with self.assertRaises(SystemExit):
                play_lift.environment({}, [])
            os.environ['PSXRS_FL60_SUPERVISE'] = '1'
            self.assertEqual(play_lift.environment({}, []), {})
            args = Mock(label='fl60-discover', env=['PSXRS_GPU_BUS=02'])
            self.assertTrue(play_supervise.discovery_run('fl60-speed', args, '00000000:02:00.0'))
            with self.assertRaises(SystemExit):
                play_supervise.discovery_run('fl60-speed', args, '00000000:04:00.0')
            with self.assertRaises(SystemExit):
                play_lift.environment({}, ['PSXRS_FL60_CACHE_DISCOVERY=1'])
            with self.assertRaisesRegex(SystemExit, 'requires'):
                play_lift.start(Mock(label='fl60-speed-a1', env=[]), {}, 'fl60-speed',
                                None, None, None)

    def test_clean_discovery_is_not_a_qualifying_run(self):
        folder = self.run.folder
        play_result.save(folder, 'run.json', dict(scenario='fl60-speed', backend='lift',
                                                  cache_discovery=True))
        play_result.save(folder, 'report.json', dict(anomalies=dict(runtime_faults=[])))
        (folder / 'report.md').write_text('# fl60-speed: failed\n')
        result = dict(cache_discovery=True, exit_code=0, steps=76, steps_done=76)
        with patch('play_result.render'), patch('play_result.sheets', return_value='complete'):
            self.assertTrue(play_result.finish(folder, result))
        self.assertEqual(result['outcome'], 'discovery only')
        self.assertFalse(result['eligible_for_60fps'])
        with self.assertRaisesRegex(ValueError, 'requires'):
            list(play_fl60_legs.measure(folder))

    def test_split_line_only_counts_once_complete_and_real_present_resets_burst(self):
        self.append(self.event(2) + self.event(2.1)[:-1])
        self.guard.check(2.2)
        self.assertEqual(self.guard.until, 5)
        self.append(b'\n')
        self.guard.check(2.3)
        self.assertAlmostEqual(self.guard.until, 6.1, places=5)
        self.guard.status('frame 2\naccepted_presents 2', 3)
        self.append(self.event(6.5))
        self.guard.check(6.6)
        self.guard.check(7)
        self.assertTrue(self.guard.reason)
