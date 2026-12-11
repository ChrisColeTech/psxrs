"""A capture at the time limit (F4 runs, 2026-12-04): one asked for 50 ms before the limit had
its pipe cancelled by the quit, the run stopped on the missing reply, and the report crashed on
it. Now none is asked for in the last second, a cut-off one is not taken, and both end the run
at its limit; the report reads a missing reply as none."""
import json
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_events
import play_host
import play_lift_run


class Run(play_lift_run.QuietRun):
    """A QuietRun whose clock and pipe are the test's."""

    def __init__(self, folder, clock, reply=None, takes=0.0):
        self.folder, self.game = folder, folder / 'game'
        self.limit, self.shots, self.frames = 360.0, 0, 100
        self.clock, self.reply, self.takes = clock, reply, takes
        self.asked, self.notes = [], []

    def now(self):
        return self.clock

    def note(self, **values):
        self.notes.append(values)

    def control(self, line, timeout=10):
        self.asked.append(line)
        self.clock += self.takes
        return self.reply


class CaptureAtLimit(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)

    def test_no_capture_is_asked_for_in_the_last_second(self):
        run = Run(self.folder, clock=359.94)
        with self.assertRaises(play_lift_run.End) as ended:
            run.capture('observation post probes')
        self.assertEqual(str(ended.exception), 'the time limit')
        self.assertEqual(run.asked, [])
        self.assertEqual(run.notes, [dict(capture_skipped='observation post probes',
                                          why='the last second of the run')])

    def test_a_capture_the_limit_cut_off_is_not_taken_and_ends_the_run(self):
        run = Run(self.folder, clock=358.9, reply=None, takes=1.2)
        with self.assertRaises(play_lift_run.End):
            run.capture('watch')
        # Paths in the host's own separator (`play_host.path`).
        self.assertEqual(run.asked, ['capture ' + play_host.path('captures', '001-watch.png')])
        self.assertEqual(run.notes[-1]['capture_not_taken'],
                         play_host.path('game', 'captures', '001-watch.png'))
        self.assertNotIn('capture', run.notes[-1])

    def test_a_capture_failing_before_the_limit_still_stops_the_run(self):
        """A timeout before the limit is retried first (test_play_capture_retry.py)."""
        run = Run(self.folder, clock=100.0, reply='error: no frame yet', takes=0.5)
        with self.assertRaises(play_lift_run.Stop):
            run.capture('watch')

    def checked(self, mute):
        """check() when the status asked for 0.5 s before the limit has no reply by then."""
        run = Run(self.folder, clock=359.5, reply=None, takes=1.0)
        run.watcher, run.front_seen, run.mute = None, True, mute
        run.process = types.SimpleNamespace(poll=lambda: None, pid=1)
        with mock.patch.object(play_lift_run.quiet_play, 'foreground', lambda: (1, 2)):
            run.check()

    def test_a_status_cut_off_by_the_limit_ends_the_run_at_its_limit(self):
        """f3-reads: the run played to its limit and was failed on that last status."""
        with self.assertRaises(play_lift_run.End):
            self.checked(mute=False)

    def test_a_player_that_had_stopped_answering_still_fails_at_the_limit(self):
        with self.assertRaises(play_lift_run.Stop):
            self.checked(mute=True)

    def test_the_report_reads_a_missing_reply_as_none(self):
        steps = self.folder / 'steps.jsonl'
        rows = [dict(ctl='capture x.png', error='operation deadline exceeded', t=360.02),
                dict(capture='game\\captures\\084-x.png', reply=None, t=360.02)]
        steps.write_text(''.join(json.dumps(row) + '\n' for row in rows), encoding='utf-8')
        events = play_events.from_steps(steps)
        self.assertEqual([event[1] for event in events], ['control-error'])


if __name__ == '__main__':
    unittest.main()
