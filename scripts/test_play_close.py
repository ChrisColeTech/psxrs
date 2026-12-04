"""G40 close-order lines: lifecycle information, not faults (synthetic player output)."""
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


if __name__ == '__main__':
    unittest.main()
