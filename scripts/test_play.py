"""Seconds-fast shell harness checks; no real source, window, pipe or GPU."""
import json
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play  # noqa: E402
import play_events  # noqa: E402
import play_png  # noqa: E402
import play_report  # noqa: E402
import play_route  # noqa: E402


def png(path, width, height, rgb):
    raw = b''.join(b'\0' + bytes(rgb) * width for _ in range(height))
    chunk = lambda kind, data: (struct.pack('>I', len(data)) + kind + data
                                + struct.pack('>I', zlib.crc32(kind + data)))
    path.write_bytes(b'\x89PNG\r\n\x1a\n'
                     + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0))
                     + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b''))


class Steps(unittest.TestCase):
    def test_wait_repeat_and_shot_names_match_nxrs(self):
        self.assertEqual(play.expand(['press A ; 4 * 2', 'shot window shell']),
                         [('press A', 4.0), ('press A', 4.0), ('shot window shell', 0.0)])
        self.assertEqual(play.shot_file('window shell view'), 'shell_view')
        with self.assertRaises(ValueError):
            play.expand([' '])

    def test_every_scenario_is_a_truthful_shell_route(self):
        for name, scenario in play.load_scenarios().items():
            with self.subTest(name):
                self.assertEqual(scenario['backend'], 'shell')
                self.assertTrue(scenario['source'] and scenario['seconds'] > 0)
                low, high = scenario['window']
                self.assertLess(low, high)
                shots = {play.shot_file(step[5:]) for step, _ in play.expand(scenario['steps'])
                         if step.startswith('shot ')}
                self.assertLessEqual(set(scenario.get('checks', {})), shots)


class Events(unittest.TestCase):
    def test_expected_unavailable_is_not_an_anomaly(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'steps.jsonl'
            path.write_text('\n'.join([
                json.dumps(dict(t=1, ctl='gfx', reply='error: gfx unavailable: runtime is not active in shell backend')),
                json.dumps(dict(t=2, ctl='capture x', error='pipe closed')),
            ]), encoding='utf-8')
            events = play_events.from_steps(path)
            self.assertEqual([(event[0], event[1]) for event in events], [(2, 'control-error')])


class Route(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        self.previous = play_route.CHECKPOINTS
        play_route.CHECKPOINTS = self.folder / 'checkpoints.json'
        self.addCleanup(setattr, play_route, 'CHECKPOINTS', self.previous)

    def test_checkpoint_then_same_picture_is_on_route(self):
        shot = self.folder / '01-shell.png'
        png(shot, 64, 36, (40, 120, 200))
        self.assertEqual(play_route.record(self.folder, 'shell', {'shell': 'icon'}), ['shell'])
        result = play_route.check(self.folder, 'shell', {'shell': 'icon'}, [shot])[0]
        self.assertFalse(result['off'])
        self.assertEqual(play_route.describe(result), '0.0')
        self.assertIsNotNone(play_png.signature(shot))


class Report(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        (self.folder / 'run.json').write_text(json.dumps(dict(
            scenario='shell', source='game.pkg', exe='psxrs-build.exe', backend='shell',
            window=[0, 3], checks={'shell': 'centered icon'})), encoding='utf-8')
        (self.folder / 'result.json').write_text(json.dumps(dict(
            outcome='completed', exit_code=0, seconds=2.0, steps_done=3, steps=3,
            step_error=None)), encoding='utf-8')
        (self.folder / 'metrics-1.csv').write_text(
            '#backend=shell\n'
            '#seconds,frames,fps,cpu_percent,private_mb,xmon,lifecycle,input_events,focused,'
            'fullscreen,window_width,window_height,captures,touch,game_available,gpu_available\n'
            '1,0,0,2,5,0,1,4,1,0,1280,720,1,0,0,0\n'
            '2,0,0,1,6,0,0,4,0,0,1280,720,1,0,0,0\n', encoding='utf-8')
        (self.folder / 'run.log').write_text(
            '[front 1.00] screenshot: %s\n' % (self.folder / '01-shell.png'), encoding='utf-8')
        (self.folder / 'steps.jsonl').write_text(json.dumps(dict(
            t=1.0, ctl='capture %s' % (self.folder / '01-shell.png'), reply='ok')) + '\n',
            encoding='utf-8')
        png(self.folder / '01-shell.png', 64, 36, (80, 120, 160))

    def test_report_names_backend_fields_sections_and_sheet(self):
        previous = play_route.CHECKPOINTS
        play_route.CHECKPOINTS = self.folder / 'checkpoints.json'
        self.addCleanup(setattr, play_route, 'CHECKPOINTS', previous)
        text = play_report.write(self.folder)
        report = json.loads((self.folder / 'report.json').read_text(encoding='utf-8'))
        self.assertEqual(report['backend'], 'shell')
        self.assertEqual(report['metrics']['input_events'], 4)
        self.assertEqual(report['sheets'], ['sheet-1.png'])
        self.assertIn('## Route checks', text)
        self.assertIn('## Anomaly timeline', text)
        self.assertIn('## Fault captures (--faults)', text)
        self.assertTrue((self.folder / 'sheet-1.png').is_file())


if __name__ == '__main__':
    unittest.main()
