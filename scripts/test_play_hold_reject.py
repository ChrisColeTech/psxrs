"""Refusals use the same simulated clock and real watch/control path as the happy case."""
from unittest.mock import patch

from test_play_clean_hold import ENV, NEON, PAD, Rig, WALK


class Reject(Rig):
    def test_wrong_scenario_or_missing_required_options(self):
        for key in ENV:
            self.run.enable_group_clock('fl60-restore-probe', {**ENV, key: 'off'})
            self.reject()
        self.run.enable_group_clock('fl60-restore-probe', dict(ENV, PSXRS_DIAG_PLAIN_PROGRESS='1'))
        self.reject()
        self.run.enable_group_clock('fl60-restore-scout', ENV)
        self.reject()
        self.assertFalse(self.calls)

    def test_no_guard_wrong_step_or_missing_clock(self):
        with patch.object(self.run, 'guard', None):
            self.reject()
        with patch.object(self.run, 'group_clock', None):
            self.reject()
        with patch.object(self.run, 'current_step', 'wait'):
            self.reject()
        with patch('play_supervise.enabled', return_value=False):
            self.reject()
        self.run.guard.is_alive.return_value = False
        self.reject()
        self.assertFalse(self.calls)

    def test_invalid_mixed_or_overlapping_commands(self):
        for lines in (('press Cross~1', WALK), (WALK, NEON), (WALK, 'end'), ('end', WALK),
                      (WALK + ' ',), ('clean-hold LUp~30',), ('clean-hold LUp~28+Circle',),
                      ('clean-hold Circle+LUp~28; end',), ('clean-hold',)):
            self.commands(*lines)
            self.reject()
        self.commands(WALK)
        self.run.pending.add('LUp')
        self.reject()
        self.run.sent = 1
        self.run.operator_acks = [('press LUp~12', self.t - 1)]
        self.commands('press LUp~12', WALK)
        self.reject()
        self.commands('press Cross~1', WALK)
        self.reject()
        self.assertFalse(self.calls)

    def test_queue_changes_during_pre_shot(self):
        self.hook = lambda line: self.commands(WALK, 'end') if line.startswith('capture ') else None
        self.reject()
        self.assertIsNone(self.press_at)
        self.assertEqual(self.run.shots, 1)

    def test_unexpected_pending_input_just_before_press(self):
        def sample():
            if self.run.clean_probe.expected.startswith('press '):
                self.run.pending.add('Cross')
            return self.sample()

        self.clock.sample.side_effect = sample
        self.reject()
        self.assertIsNone(self.press_at)

    def test_stop_between_last_check_and_dispatch(self):
        def sample():
            if self.run.clean_probe.expected.startswith('press '):
                self.run.guard.reason = 'interrupted'
            return self.sample()

        self.clock.sample.side_effect = sample
        self.reject()
        self.assertIsNone(self.press_at)
        self.assertEqual(self.calls[-1], 'status')

    def test_append_during_hold_is_not_dispatched(self):
        self.hook = lambda line: self.commands(WALK, 'press Cross~1') if self.press_at else None
        self.reject()
        self.assertEqual(self.calls[-2:], ['press LUp~28', 'status'])

    def test_already_stopped_never_calls_pipe(self):
        self.run.guard.reason = 'prior stop'
        self.reject()
        self.assertFalse(self.calls)

    def test_stop_during_pre_shot(self):
        def stop(line):
            if line.startswith('capture '):
                self.run.guard.reason = 'fatal'

        self.hook = stop
        self.reject()
        self.assertTrue(self.calls[-1].startswith('capture '))
        self.assertIsNone(self.press_at)

    def test_owner_lost_during_hold(self):
        def busy(line):
            if self.press_at:
                self.run.watcher.found = 'busy'

        self.hook = busy
        self.reject()
        self.assertEqual(self.calls[-2:], ['press LUp~28', 'status'])

    def test_no_start_room_or_end_margin(self):
        self.t = 829
        self.run.guard.until = 833
        self.reject()
        self.assertFalse(self.calls)

    def test_shorter_run_uses_earlier_deadline(self):
        self.run.limit = self.t + 35
        self.reject()
        self.assertFalse(self.calls)

    def test_deadline_interruption_before_ack(self):
        def expire(line):
            if line.startswith('press '):
                self.run.deadline.timer_fired = self.t

        self.hook = expire
        self.reject()
        self.assertEqual(self.calls[-1], 'press LUp~28')
        self.assertEqual(self.run.pending, {'LUp'})

    def test_conflicting_acknowledgement(self):
        self.hook = lambda line: 'pressed Circle' if line.startswith('press ') else None
        self.reject()
        self.assertEqual(self.calls[-1], 'press LUp~28')

    def test_invalid_press_request_clock_stops_before_pipe(self):
        def sample():
            if self.run.clean_probe.expected.startswith('press '):
                return dict(error='counter failed')
            return self.sample()

        self.clock.sample.side_effect = sample
        self.reject()
        self.assertIsNone(self.press_at)
        self.assertFalse(self.run.pending)

    def test_frequency_change_after_ack(self):
        self.clock.sample.side_effect = lambda: dict(self.sample(), hz=7) if self.press_at \
            else self.sample()
        self.reject()
        self.assertEqual(self.calls[-1], 'press LUp~28')

    def test_pre_shot_recheck_finds_active_controls(self):
        def held(line):
            if self.run.shots and line == 'status':
                return 'frame 15\naccepted_presents 15\nlifecycle running\neffective_input ' + (
                    PAD % ('', 0))

        self.hook = held
        self.reject()
        self.assertIsNone(self.press_at)
        self.assertEqual(self.run.shots, 1)

    def test_no_initial_advance(self):
        self.advance = False
        self.reject()
        self.assertEqual(self.run.shots, 0)

    def test_late_reply_cannot_authorize_press(self):
        def slow(line):
            if self.run.shots and line == 'status':
                self.t += 1.1

        self.hook = slow
        self.reject()
        self.assertIsNone(self.press_at)

    def test_unexpected_button_interruption(self):
        def wrong(line):
            if self.press_at:
                self.circle = True

        self.hook = wrong
        self.reject()
        self.assertEqual(self.calls[-2:], ['press LUp~28', 'status'])

    def test_no_active_sample(self):
        self.override = 0
        self.reject()
        self.assertEqual(self.calls[-2:], ['press LUp~28', 'status'])

    def test_early_neutral(self):
        self.override = 26
        self.reject()
        self.assertEqual(self.run.shots, 1)

    def test_late_neutral(self):
        self.override = 30
        self.reject()
        self.assertLess(self.t - self.press_at, 30)

    def test_no_progress_after_neutral(self):
        def freeze(line):
            if self.press_at and self.t - self.press_at >= 28:
                self.advance = False

        self.hook = freeze
        self.reject()
        self.assertTrue(any(e.get('clean_hold') == 'neutral' for e in self.events()))

    def test_reactivation_after_neutral(self):
        def rebound(line):
            if self.press_at and self.t - self.press_at > 28.2:
                self.duration = 30

        self.hook = rebound
        self.reject()
        self.assertTrue(any(e.get('clean_hold') == 'neutral' for e in self.events()))
