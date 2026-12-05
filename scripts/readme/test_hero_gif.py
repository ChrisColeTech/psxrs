"""Quick checks of the README GIF tools' pure parts (no window, no ffmpeg, no game)."""
import tempfile
import unittest
from pathlib import Path

from readme import record

try:
    from PIL import Image
    from readme import hero_gif
except ImportError:  # Pillow is needed only to compose the GIF
    hero_gif = None


@unittest.skipIf(hero_gif is None, 'Pillow is not installed')
class Timeline(unittest.TestCase):
    def test_keys_interpolate_and_hold(self):
        keys = [(0, 10.0), (2, 110.0), (3, 110.0)]
        self.assertEqual(hero_gif.lerp_keys(keys, -1), 10.0)
        self.assertEqual(hero_gif.lerp_keys(keys, 1), 60.0)
        self.assertEqual(hero_gif.lerp_keys(keys, 2.5), 110.0)
        self.assertEqual(hero_gif.lerp_keys(keys, 9), 110.0)

    def test_newest_frame_at_or_before(self):
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, 'frames.times').write_text('00001\t2.0\n00000\t1.0\n# 00002 lost\n')
            source = hero_gif.Source(folder)
            self.assertEqual([source.index(t) for t in (0.5, 1.0, 1.9, 2.0, 99)],
                             [0, 0, 0, 1, 1])
            self.assertEqual(source.files[1].name, '00001.png')

    def test_beats_speed_up_and_step(self):
        beats = [dict(src='L', len=1.0, map=[(0, 0.0), (1, 80.0)]),
                 dict(src='T', len=1.0, map=[(0, 100.0), (1, 101.0)], q=2)]
        times = [at - hero_gif.B for _, _, at in hero_gif.frames_of(beats, 4)]
        self.assertEqual(times[:4], [0.0, 20.0, 40.0, 60.0])
        # q=2: the capture time steps every half second, so frames repeat in pairs
        self.assertEqual(times[4:], [100.0, 100.0, 100.5, 100.5])

    def test_games_are_letterboxed_into_the_launcher_shape(self):
        self.assertEqual(hero_gif.fit((1920, 1080)), (0, 26, 960, 540))
        self.assertEqual(hero_gif.fit((1024, 631)), (0, 0, 960, 592))
        frame = hero_gif.letterbox(Image.new('RGB', (1920, 1080), (255, 255, 255)))
        self.assertEqual((frame.size, frame.getpixel((5, 5)), frame.getpixel((5, 300))),
                         ((960, 592), (0, 0, 0), (255, 255, 255)))

    def test_the_magnifier_stays_in_the_frame(self):
        for rect in [(0, 0, 10, 10), (1000, 600, 1024, 631), (400, 300, 500, 340)]:
            (sx, sy, sw, sh), (ox, oy, ow, oh) = hero_gif.lens_geometry(rect, 1.0)
            self.assertTrue(0 <= sx and sx + sw <= hero_gif.SW + 1e-6, rect)
            self.assertTrue(0 <= sy and sy + sh <= hero_gif.SH + 1e-6, rect)
            self.assertTrue(0 <= ox and ox + ow <= hero_gif.W and oy + oh <= hero_gif.H, rect)
            self.assertAlmostEqual(ow / sw, hero_gif.Z * hero_gif.K)

    def test_every_beat_is_well_formed(self):
        for beat in hero_gif.BEATS:
            self.assertIn(beat['src'], hero_gif.SOURCES)
            keys = [t for t, _ in beat['map']]
            self.assertEqual(keys, sorted(keys))
            for on, off, _ in beat.get('lens', []) + beat.get('rings', []):
                self.assertTrue(0 <= on < off <= beat['len'] + 1e-6, beat)
            for at, _ in beat.get('clicks', []):
                self.assertTrue(0 < at < beat['len'], beat)


class Session(unittest.TestCase):
    def test_scenarios_drive_both_games_past_their_fast_shot(self):
        for game in record.GAMES:
            steps = record.steps_of(game['scenario'])
            self.assertTrue(any(step.startswith('press ') for step, _ in steps), game)
            self.assertIn('shot ' + game['fast'], [step for step, _ in steps], game)

    def test_settings_keep_the_library_and_set_the_recording(self):
        library = record.settings(dict(games=[1], schema=1), Path('D:/x/out'))
        self.assertEqual((library['games'], library['outputRoot']), ([1], 'D:/x/out'))
        self.assertTrue(library['consolePanel']['visible'])
        self.assertEqual((library['window']['width'], library['window']['height']), (1024, 600))


if __name__ == '__main__':
    unittest.main()
