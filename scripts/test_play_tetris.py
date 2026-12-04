"""C1 sustained Tetris placement against a simulated board (fake pipe, no captures read)."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_activity
import play_controls
import play_tetris_model as model
from play_board import normalized, rotated
from test_play_controls import Run

I, O, T = {(3, 0), (4, 0), (5, 0), (6, 0)}, {(4, 0), (5, 0), (4, 1), (5, 1)}, \
    {(3, 0), (4, 0), (5, 0), (4, 1)}


class Board:
    """Applies the commands the run sent since the last look, then shows the board."""
    def __init__(self, run, pieces, double_long_drops=False, start=(), trail=False,
                 countdown=0):
        self.countdown = countdown
        self.run, self.pieces, self.seen = run, list(pieces), 0
        self.settled, self.piece = set(start), set(self.pieces.pop(0))
        self.double, self.held, self.over = double_long_drops, None, False
        self.trail, self.fading = trail, set()

    def spawn(self):
        self.piece = set(self.pieces.pop(0) if self.pieces else T)
        if self.piece & self.settled:
            self.over = True

    def land(self):
        placed = model.landing(normalized(self.piece), min(x for x, _ in self.piece),
                               self.settled)
        if placed is None:  # locks above the visible board: the game ends
            self.over = True
            return
        self.settled, _ = model.clear(self.settled | placed)
        if self.trail:  # the hard drop's fading streak above the landing, seen once
            self.fading = {(x, y) for x, _ in placed for y in range(5, 10)} - self.settled
        self.spawn()

    def apply(self, command):
        verb, name = command.split()[0], command.split()[1].split('~')[0]
        if verb != 'press' or self.over:
            return
        if name == 'Cross':
            left, top = min(x for x, _ in self.piece), min(y for _, y in self.piece)
            self.piece = {(left + x, top + y) for x, y in rotated(self.piece)}
        elif name in ('Left', 'Right'):
            step = 1 if name == 'Right' else -1
            moved = {(x + step, y) for x, y in self.piece}
            if all(0 <= x < 10 and (x, y) not in self.settled for x, y in moved):
                self.piece = moved
        elif name == 'Up':
            self.land()
            if self.double and float(command.split('~')[1]) >= 0.15:
                self.land()  # the G41 shape: a long hold lands the next piece too
        elif name == 'L1' and self.held is None:
            self.held = self.piece
            self.spawn()

    def observe(self, path):
        for command in self.run.commands[self.seen:]:
            self.apply(command)
        self.seen = len(self.run.commands)
        if self.countdown:
            self.countdown -= 1
            return dict(state='countdown', reason='simulated')
        if self.over:
            return dict(state='game-over', reason='simulated')
        shown, self.fading = self.settled | (self.fading - self.piece), set()
        return dict(state='play', piece=sorted(self.piece), colour='blue', hold=bool(self.held),
                    settled=sorted((x, y, 'gray') for x, y in shown))


class Sustained(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)

    def drive(self, pieces, seconds=60, **options):
        run = Run(self.folder)
        run.pause = run.wait
        board = Board(run, pieces, **options)
        c = play_controls.Controller(run, dict(kind='tetris', sustain=seconds), board)
        c.drive()
        return c, board, play_activity.load(self.folder)

    def test_placements_verify_clear_lines_and_hold_and_pass_the_gate(self):
        c, board, result = self.drive([I, O, T, I, O, I, I] * 8, seconds=40)
        stats = result['sustained']
        self.assertGreater(stats['pieces'], 5)
        self.assertEqual(stats['mismatches'], 0)
        self.assertGreater(stats['lines'], 0)
        self.assertEqual(stats['hold'], dict(button='L1', verified=True))
        self.assertTrue(result['sustained_verified'])
        self.assertTrue(result['input_response_verified'])
        self.assertFalse(stats['game_over'])
        holds = [drop['hold'] for drop in stats['drops']]
        self.assertEqual(holds[:4], [0.15] * 4)
        self.assertTrue(all(hold == 0.05 for hold in holds[4:]))
        presses = [cmd for cmd in c.run.commands if cmd.startswith('press')]
        self.assertEqual(len(presses), len([cmd for cmd in c.run.commands
                                            if cmd.startswith('release')]))

    def test_the_mode_completing_ends_the_sample_without_an_error_or_a_pass(self):
        run = Run(self.folder)
        run.pause = run.wait
        board = Board(run, [I, O, T] * 20)
        real = board.observe
        board.observe = lambda path: (dict(state='complete', reason='simulated')
                                      if len(run.commands) > 40 else real(path))
        c = play_controls.Controller(run, dict(kind='tetris', sustain=200), board)
        c.drive()
        result = play_activity.load(self.folder)
        self.assertTrue(result['sustained']['completed'])
        self.assertFalse(result['sustained']['game_over'])
        self.assertFalse(result['sustained_verified'])  # shorter than its budget

    def test_lean_play_takes_fewer_captures_and_lands_exactly(self):
        counts = {}
        for lean in (False, True):
            folder = self.folder / str(lean)
            folder.mkdir()
            run = Run(folder)
            run.pause = run.wait
            board = Board(run, [I, O, T, I, O, I, I] * 8)
            spec = dict(kind='tetris', sustain=40, lean=lean)
            play_controls.Controller(run, spec, board).drive()
            result = play_activity.load(folder)
            stats = result['sustained']
            self.assertEqual(stats['mismatches'], 0)
            self.assertTrue(result['input_response_verified'])
            counts[lean] = len(result['observations']) / stats['pieces']
        self.assertLess(counts[True], counts[False])  # captures per piece

    def test_the_countdown_is_waited_out_before_the_first_piece(self):
        c, _, result = self.drive([I, O, T] * 20, seconds=20, countdown=12)  # ~12 s of 2, 1, GO!
        self.assertGreater(result['sustained']['pieces'], 0)
        self.assertEqual(result['sustained']['reason'], 'sustained budget completed')

    def test_the_drop_trail_is_waited_out_not_counted_as_cells(self):
        _, _, result = self.drive([I, O, T, I, O, I, I] * 8, seconds=40, trail=True)
        self.assertEqual(result['sustained']['mismatches'], 0)
        self.assertGreater(result['sustained']['pieces'], 5)

    def test_double_landing_from_a_long_hold_is_a_mismatch_not_a_pass(self):
        _, _, result = self.drive([I, O, T] * 30, seconds=30, double_long_drops=True)
        drops = result['sustained']['drops']
        self.assertTrue(any(not d['exact'] and d['hold'] == 0.15 for d in drops))
        self.assertTrue(all(d['exact'] for d in drops if d['hold'] == 0.05))
        self.assertFalse(result['sustained_verified'])

    def test_game_over_ends_the_sample_and_fails_the_gate(self):
        tall = {(x, y) for x in range(10) for y in range(4, 20) if x != 9}
        _, _, result = self.drive([O] * 40, seconds=200, start=tall)
        self.assertTrue(result['sustained']['game_over'])
        self.assertIsNotNone(result['game_over_at'])
        self.assertFalse(result['sustained_verified'])


class Model(unittest.TestCase):
    def test_landing_clear_and_best_take_the_line(self):
        floor = {(x, 19) for x in range(10) if x not in (4, 5, 6, 7)}
        plan = model.best(I, floor)
        self.assertEqual((plan['left'], plan['lines']), (4, 1))
        self.assertEqual(plan['after'], set())
        self.assertIsNone(model.landing(normalized(I), 8, set()))

    def test_turns_and_direction(self):
        target = rotated(normalized(T))
        self.assertEqual(model.turns(T, target, 1), 1)
        self.assertEqual(model.turns(T, target, -1), 3)
        self.assertEqual(model.direction(T, target), 1)
        self.assertIsNone(model.direction(O, O))


if __name__ == '__main__':
    unittest.main()
