"""G40 close-order lines: Windows timestamps and Mac worker/front evidence."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_close
import play_progress
import play_result

GOOD = ['close-order 100.000 window: close requested: the window stays until presentation '
        'detaches',
        'close-order 100.010 gpu: presentation stop: new device access refused; draining',
        'close-order 100.020 gpu: presentation detached: swapchain retired, surface destroyed',
        'close-order 100.030 window: presentation detached; destroying window',
        'close-order 100.040 window: DestroyWindow returned (destroyed true)']
SURFACE = ('lift import failed: library=libSceVideoOut function=sceVideoOutSubmitFlip '
           'reason=gpu present: Vulkan surface capability query failed with VkResult -1000000000')
WORKER = ['close-order 164.371 presentation close: presentation stop: new device access '
          'refused; draining the current user',
          'close-order 164.371 presentation close: presentation detached: swapchain retired, '
          'surface destroyed']
MAC = ['[front     0.00] control socket: /tmp/psxrs/psxrs_ctl_42.sock',
       '[front    64.34] ctl: quit',
       '[front    64.35] quit: control socket',
       '[front    64.39] presentation detached; closing window',
       '[front    64.39] psxrs shell closed']


class Close(unittest.TestCase):
    def write(self, lines):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        folder = Path(temp.name)
        (folder / 'player.out.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8')
        return folder

    def test_ordered_quit_closes_g40_and_is_not_a_fault(self):
        folder = self.write(GOOD)
        found = play_close.summary(folder)
        self.assertTrue(found['g40']['closed'])
        self.assertEqual(len(found['steps']), 5)
        self.assertEqual(play_result.runtime_faults(folder), [])
        self.assertFalse(any(play_progress.fault(line) for line in GOOD))
        self.assertIn('G40 closed by this quit: True', '\n'.join(play_close.markdown(found)))

    def test_destroy_before_detach_failed_present_or_surface_error_keep_g40_open(self):
        early = GOOD[:4] + ['close-order 100.015 window: DestroyWindow returned (destroyed true)']
        cases = [early,  # stamps, not line order, decide (two threads write these lines)
                 GOOD + ['close-order 100.050 gpu: present failed: surface lost'],
                 GOOD + [SURFACE]]
        for lines in cases:
            with self.subTest(last=lines[-1][:40]):
                self.assertFalse(play_close.summary(self.write(lines))['g40']['closed'])
        # The surface error line itself stays a runtime fault.
        self.assertEqual(len(play_result.runtime_faults(self.write(GOOD + [SURFACE]))), 1)

    def test_no_close_lines_is_unknown_not_closed(self):
        self.assertIsNone(play_close.summary(self.write(['nothing']))['g40']['closed'])

    def mac(self, worker=WORKER, front=MAC):
        folder = self.write(worker)
        (folder / 'game').mkdir()
        (folder / 'game/run.log').write_text('\n'.join(front) + '\n', encoding='utf-8')
        return folder

    def test_mac_uses_worker_then_front_acknowledgement_and_shell_even_at_equal_stamps(self):
        folder = self.mac()
        found = play_close.summary(folder)
        self.assertTrue(found['g40']['closed'])
        text = '\n'.join(play_close.markdown(found))
        self.assertIn('presentation close: presentation detached', text)
        self.assertIn('presentation detached; closing window', text)
        self.assertIn('psxrs shell closed', text)
        self.assertNotIn('DestroyWindow', text)

    def test_mac_does_not_accept_receipt_only_partial_or_repeated_sequences(self):
        cases = [([], MAC), (WORKER[:1], MAC), (WORKER, MAC[:2] + MAC[3:]),
                 (WORKER, MAC[:3] + MAC[4:]), (WORKER, MAC[:-1]),
                 (WORKER, MAC + MAC), (WORKER + WORKER, MAC), (WORKER, MAC[:1] + MAC),
                 ([s.replace('presentation close:', 'window:') for s in WORKER], MAC),
                 (WORKER[:1] + [WORKER[1].replace(', surface destroyed', '')], MAC),
                 (WORKER, MAC[:3] + ['[front 64.38] ctl: ' + play_close.MAC_DETACHED, MAC[4]])]
        for worker, front in cases:
            with self.subTest(worker=worker, front=front):
                self.assertFalse(play_close.summary(self.mac(worker, front))['g40']['closed'])

    def test_mac_rejects_reversed_order_in_either_clock_domain(self):
        cases = [(WORKER[::-1], MAC), (WORKER, MAC[:3] + MAC[3:][::-1]),
                 (WORKER, MAC[:-1] + [MAC[-1].replace('64.39', '64.38')]),
                 ([WORKER[0].replace('164.371', '164.400'), WORKER[1]], MAC),
                 (WORKER, MAC[:2] + [MAC[3], MAC[2], MAC[4]])]
        for worker, front in cases:
            with self.subTest(worker=worker, front=front):
                self.assertFalse(play_close.summary(self.mac(worker, front))['g40']['closed'])

    def test_mixed_windows_and_mac_cannot_pass_either_route(self):
        for worker, front in [(GOOD, MAC), (WORKER + GOOD, MAC), (GOOD, MAC[:1]),
                              (WORKER, MAC + ['[front 64.40] quit: control pipe'])]:
            with self.subTest(worker=worker, front=front):
                self.assertFalse(play_close.summary(self.mac(worker, front))['g40']['closed'])
        folder = self.mac(front=MAC[:3])
        (folder / 'run.log').write_text('\n'.join(MAC[3:]), encoding='utf-8')
        self.assertFalse(play_close.summary(folder)['g40']['closed'])

    def test_mac_close_and_surface_failures_override_success(self):
        for line in ['fatal: presentation could not detach before window destruction',
                     'presentation detach failed: timeout', 'present failed', SURFACE,
                     'VK_ERROR_DEVICE_LOST', 'surface lost']:
            with self.subTest(line=line):
                self.assertFalse(play_close.summary(self.mac(WORKER + [line]))['g40']['closed'])
                folder = self.mac(front=MAC + ['[front 64.40] ' + line])
                self.assertFalse(play_close.summary(folder)['g40']['closed'])
        folder = self.mac(WORKER + ['close-order 164.372 gpu: close failed'])
        self.assertFalse(play_close.summary(folder)['g40']['closed'])

    def test_mac_rejects_stale_worker_or_failed_player_when_result_is_available(self):
        folder = self.mac()
        for code, spawn, expected in [(0, 100, True), (-15, 100, False),
                                      (0, 200, False), (0, 1, False)]:
            with self.subTest(code=code, spawn=spawn):
                result = dict(exit_code=code, spawned_unix=spawn, seconds=64.5)
                (folder / 'result.json').write_text(json.dumps(result), encoding='utf-8')
                self.assertEqual(play_close.summary(folder)['g40']['closed'], expected)

    def test_mac_worker_must_fit_between_quit_and_front_acknowledgement(self):
        slow = [WORKER[0].replace('164.371', '163.000'), WORKER[1]]
        self.assertFalse(play_close.summary(self.mac(slow))['g40']['closed'])
        early = [line.replace('64.', '60.') for line in MAC[:-1]] + MAC[-1:]
        folder = self.mac(front=early)
        result = dict(exit_code=0, spawned_unix=100, seconds=64.5)
        (folder / 'result.json').write_text(json.dumps(result), encoding='utf-8')
        self.assertFalse(play_close.summary(folder)['g40']['closed'])

    def test_mac_close_does_not_erase_restart_warning_or_recovered_capture(self):
        warning = '[mvk-warn] VK_ERROR_FEATURE_NOT_PRESENT: primitive restart'
        busy = '[front 27.53] error: game capture unavailable: no retained game frame'
        folder = self.mac([warning] + WORKER, [busy] + MAC)
        before = play_result.runtime_faults(folder)
        self.assertEqual([row['text'] for row in before], [warning, busy])
        self.assertTrue(play_close.summary(folder)['g40']['closed'])
        self.assertEqual(play_result.runtime_faults(folder), before)


if __name__ == '__main__':
    unittest.main()
