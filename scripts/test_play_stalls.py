"""Frames over 100 ms by dominant phase, with compile counts (synthetic frame rows only)."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_frames
import play_stalls

HEADER = '#end_ms,interval_ms,flip_ms,submits,submit_ms,reads_ms,programs_ms,shaders,pipelines'


class Stalls(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        (self.folder / 'result.json').write_text(json.dumps(dict(spawned_unix=1000.0)))
        (self.folder / 'steps.jsonl').write_text(
            '{"t": 3, "capture": "x.png", "requested_at": 3.0, "reply_at": 3.1}\n')

    def write(self, header, rows):
        lines = ['#start_unix_ms=1000000', header] + rows
        (self.folder / 'frames.csv').write_text('\n'.join(lines) + '\n', encoding='utf-8')

    def test_new_columns_are_read_and_groups_carry_compile_counts(self):
        self.write(HEADER, [
            '1000.0,20.0,1.0,1,10.0,5.0,2.0,0,0',
            '1200.0,200.0,1.0,1,190.0,20.0,160.0,3,2',   # programs: compiles
            '1400.0,200.0,1.0,1,180.0,150.0,20.0,0,0',   # reads
            '1600.0,200.0,1.0,1,170.0,20.0,140.0,1,1',   # programs again
            '2000.0,400.0,1.0,1,20.0,5.0,5.0,0,0',       # outside submit
            '3050.0,150.0,1.0,1,140.0,130.0,5.0,0,0'])  # overlaps the capture at 3.0 s
        start, rows = play_frames.read(self.folder / 'frames.csv')
        self.assertEqual(rows[1]['extra'], dict(reads_ms=20.0, programs_ms=160.0, shaders=3.0,
                                                pipelines=2.0))
        found = {entry['phase']: entry for entry in play_stalls.table(self.folder, [[0, 10]])}
        self.assertEqual(found['programs']['frames'], 2)
        self.assertEqual(found['programs']['counts'], dict(shaders=4.0, pipelines=3.0))
        self.assertEqual(found['reads']['frames'], 1)
        self.assertEqual(found['outside submit']['max_ms'], 400.0)
        self.assertEqual(found['capture']['frames'], 1)
        text = '\n'.join(play_stalls.markdown(list(found.values())))
        self.assertIn('| programs | 2 |', text)
        self.assertIn('pipelines 3, shaders 4', text)

    def test_old_rows_group_the_submit_as_one_phase(self):
        self.write('#end_ms,interval_ms,flip_ms,submits,submit_ms',
                   ['1000.0,20.0,1.0,1,10.0', '1200.0,200.0,1.0,1,180.0'])
        found = play_stalls.table(self.folder, [[0, 10]])
        self.assertEqual([(entry['phase'], entry['frames']) for entry in found], [('submit', 1)])
        self.assertEqual(found[0]['counts'], {})


if __name__ == '__main__':
    unittest.main()
