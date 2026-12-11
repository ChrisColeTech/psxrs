"""Bounded capture recovery: ambiguous timeouts wait for late files; completed busy replies
can be reissued after frame progress without resetting the deadline. Stand-in run: the test's
clock, status and pipe; no game or device."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_capture_retry
import play_lift_run

TIMED_OUT = 'error: command timed out'


class Run(play_lift_run.QuietRun):
    """`replies` answers each capture in turn; the capture whose number is `lands_on` writes its
    file (0: none does). Each status takes a second and adds `advance` frames."""

    def __init__(self, folder, replies, lands_on, advance=10, answering=True):
        self.folder, self.game = folder, folder / 'game'
        self.limit, self.shots, self.frames = 360.0, 0, 100
        self.clock, self.mute, self.replies, self.lands_on = 100.0, False, list(replies), lands_on
        self.advance, self.answering = advance, answering
        self.captures, self.notes, self.said = 0, [], []

    def now(self):
        return self.clock

    def note(self, **values):
        self.notes.append(values)

    def say(self, text):
        self.said.append(text)

    def check(self):
        self.clock += 1.0
        self.mute = not self.answering
        if self.answering:
            self.frames += self.advance

    def control(self, line, timeout=10):
        self.captures += 1
        if self.captures == self.lands_on:
            target = self.game / line.split(' ', 1)[1]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(b'png')
        return self.replies.pop(0)


class CaptureRetry(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        sleeping = mock.patch.object(play_capture_retry.time, 'sleep', lambda seconds: None)
        sleeping.start()
        self.addCleanup(sleeping.stop)

    def retries(self, entry):
        return [note for note in entry.notes if 'capture_retry' in note]

    def test_a_slow_game_gets_one_retry_and_its_capture_counts(self):
        run = Run(self.folder, [TIMED_OUT, TIMED_OUT], lands_on=2)
        path = run.capture('controls after close')
        self.assertTrue(path.is_file())
        self.assertEqual(run.captures, 2)
        retry = self.retries(run)[0]
        self.assertEqual((retry['outcome'], retry['waited']), ('taken', 1.0))
        self.assertEqual(run.notes[-1]['reply'], 'captured (retried)')
        self.assertEqual(run.notes[-1]['status_frame_before'], 100)
        self.assertIn('retried, taken after 1.0 s more', run.said[0])

    def test_the_first_request_landing_late_is_not_asked_for_again(self):
        run = Run(self.folder, [TIMED_OUT], lands_on=1)
        run.capture('controls after close')
        self.assertEqual(run.captures, 1)
        self.assertEqual(self.retries(run)[0]['outcome'], 'taken')

    def test_a_player_that_stopped_answering_ends_the_run(self):
        run = Run(self.folder, [TIMED_OUT], lands_on=0, answering=False)
        with self.assertRaises(play_lift_run.Stop) as stopped:
            run.capture('watch')
        self.assertIn('not answering its status', str(stopped.exception))
        self.assertEqual(run.captures, 1)
        self.assertEqual(self.retries(run)[0]['outcome'], 'not retried')

    def test_a_player_whose_frames_stopped_ends_the_run(self):
        run = Run(self.folder, [None], lands_on=0, advance=0)
        with self.assertRaises(play_lift_run.Stop) as stopped:
            run.capture('watch')
        self.assertIn('its frames stopped at 100', str(stopped.exception))
        self.assertEqual(run.captures, 1)

    def test_a_second_timeout_ends_the_run(self):
        run = Run(self.folder, [TIMED_OUT, TIMED_OUT], lands_on=0)
        with self.assertRaises(play_lift_run.Stop) as stopped:
            run.capture('watch')
        self.assertIn('timed out twice', str(stopped.exception))
        self.assertEqual(run.captures, 2)
        retry = self.retries(run)[0]
        self.assertEqual((retry['outcome'], retry['waited']), ('timed out again', 30.0))

    def test_a_busy_presenter_is_asked_again_once_the_frames_advance(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy, 'captured'], lands_on=2, advance=0)
        statuses = iter([0, 0, 0, 5])

        def check():
            run.clock += 1.0
            run.frames += next(statuses, 5)

        run.check = check
        path = run.capture('crawl')
        self.assertTrue(path.is_file())
        self.assertEqual(run.captures, 2)
        self.assertEqual(self.retries(run)[0]['outcome'], 'taken')

    def test_a_long_cold_frame_leaves_the_file_its_whole_wait(self):
        # firstlight-walk, W1 2026-12-10: the frames advanced 29.9 s into the retry.
        run = Run(self.folder, [TIMED_OUT, TIMED_OUT], lands_on=0, advance=0)
        statuses = iter([0] * 40 + [5])

        def check():
            run.clock += 1.0
            run.frames += next(statuses, 5)
            if run.clock >= 165.0:  # the file comes ~24 s after the frames advanced
                target = run.game / 'captures' / '001-watch.png'
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(b'png')

        run.check = check
        path = run.capture('watch')
        self.assertTrue(path.is_file())
        self.assertEqual(run.captures, 2)
        self.assertEqual(self.retries(run)[0]['outcome'], 'taken')

    def test_frames_stopped_past_their_wait_end_the_run(self):
        run = Run(self.folder, [TIMED_OUT], lands_on=0, advance=0)
        with self.assertRaises(play_lift_run.Stop) as stopped:
            run.capture('watch')
        self.assertIn('its frames stopped at 100', str(stopped.exception))
        self.assertGreaterEqual(run.clock - 100.0, play_capture_retry.FRAMES_WAIT)

    def test_any_other_capture_error_still_stops_at_once(self):
        run = Run(self.folder, ['error: no frame yet'], lands_on=0)
        with self.assertRaises(play_lift_run.Stop):
            run.capture('watch')
        self.assertEqual((run.captures, self.retries(run)), (1, []))

    def test_completed_busy_replies_are_reissued_after_new_frame_progress(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy, busy, 'captured'], lands_on=3)
        requested_frames = []
        control = run.control

        def tracked(line, timeout=10):
            requested_frames.append(run.frames)
            return control(line, timeout)

        run.control = tracked
        path = run.capture('cold-load')
        self.assertTrue(path.is_file())
        self.assertEqual(run.captures, 3)
        self.assertTrue(all(b > a for a, b in zip(requested_frames, requested_frames[1:])))

    def test_perpetual_busy_never_resets_the_fixed_file_deadline(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy] * 100, lands_on=0)
        with self.assertRaises(play_lift_run.Stop):
            run.capture('cold-load')
        self.assertGreater(run.captures, 2)
        self.assertLessEqual(run.clock, 101.0 + play_capture_retry.RETRY_WAIT)

    def test_busy_is_not_reissued_without_further_frame_progress(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy, busy], lands_on=0)

        def check():
            run.clock += 1.0
            if run.clock == 101.0:
                run.frames += 1

        run.check = check
        with self.assertRaises(play_lift_run.Stop):
            run.capture('cold-load')
        self.assertEqual(run.captures, 2)

    def test_status_loss_after_busy_stops_without_another_capture(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy, busy], lands_on=0)

        def check():
            run.clock += 1.0
            run.frames += 1
            run.mute = run.clock >= 102.0

        run.check = check
        with self.assertRaises(play_lift_run.Stop) as stopped:
            run.capture('cold-load')
        self.assertIn('not answering its status', str(stopped.exception))
        self.assertEqual(run.captures, 2)

    def test_replacement_hard_error_is_not_hidden_by_waiting_for_a_file(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy, 'error: cannot write capture'], lands_on=0)
        with self.assertRaises(play_lift_run.Stop) as stopped:
            run.capture('cold-load')
        self.assertIn('cannot write capture', str(stopped.exception))
        self.assertEqual(run.clock, 101.0)

    def test_transport_timeout_after_busy_reissue_waits_for_the_late_file(self):
        busy = 'error: game capture unavailable: no retained game frame'
        run = Run(self.folder, [busy, busy, TIMED_OUT], lands_on=0)

        def check():
            run.clock += 1.0
            run.frames += 1
            if run.clock >= 107.0:
                target = run.game / 'captures' / '001-cold_load.png'
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(b'png')

        run.check = check
        path = run.capture('cold-load')
        self.assertTrue(path.is_file())
        self.assertEqual(run.captures, 3)


if __name__ == '__main__':
    unittest.main()
