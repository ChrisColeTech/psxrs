import sys
from pathlib import Path
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_board as board


def picture(piece, settled=(), colour='blue', **options):
    grid = [[None]*10 for _ in range(20)]
    for x, y, c in settled: grid[y][x] = c
    for x, y in piece: grid[y][x] = colour
    return board.classify(grid, **options)


class Board(unittest.TestCase):
    def test_countdown_unknown_and_gray_end_transition(self):
        self.assertEqual(picture([], queue_present=False)['state'], 'countdown')
        self.assertEqual(picture([])['state'], 'unknown')
        self.assertEqual(picture([], [(x,19,'gray') for x in range(10)])['state'], 'game-over')
        self.assertEqual(picture([(4,3),(4,4),(4,5),(4,6)], border=False)['state'], 'unknown')
    def test_lateral_requires_actual_board_translation(self):
        cells = {(3,3),(4,3),(5,3),(4,4)}
        before = picture(cells)
        self.assertTrue(board.response('lateral',before,picture({(x-1,y+1) for x,y in cells})))
        self.assertFalse(board.response('lateral',before,picture({(x,y+1) for x,y in cells})))
        self.assertEqual(board.lateral(before), ('Left',-1))
    def test_rotation_requires_changed_orientation_not_fall_or_square(self):
        cells = {(3,3),(4,3),(5,3),(4,4)}
        after = {(x+3,y+3) for x,y in board.rotated(cells)}
        self.assertTrue(board.response('rotation',picture(cells),picture(after)))
        square = {(3,3),(4,3),(3,4),(4,4)}
        self.assertFalse(board.response('rotation',picture(square),picture(square)))
    def test_landing_requires_expected_cells_to_join_stack(self):
        old = picture({(3,3),(4,3),(5,3),(6,3)})
        next_piece = {(4,1),(5,1),(4,2),(5,2)}
        settled = [(x,19,'blue') for x in range(3,7)]
        self.assertTrue(board.response('landing',old,picture(next_piece,settled,'yellow')))
        self.assertFalse(board.response('landing',old,picture(next_piece,colour='yellow')))
    def test_ambiguous_two_floating_pieces_are_unknown(self):
        cells = {(1,1),(2,1),(1,2),(2,2),(6,1),(7,1),(6,2),(7,2)}
        self.assertEqual(picture(cells)['state'], 'unknown')
    def test_synthetic_pixel_grid_excludes_background_and_outline(self):
        rows = [bytearray(1920*3) for _ in range(1080)]
        def paint(x,y,rgb):
            for dy in (-2,0,2):
                for dx in (-2,0,2): rows[y+dy][(x+dx)*3:(x+dx)*3+3] = bytes(rgb)
        for x,y in ((754,300),(754,600),(1166,300),(1166,600)): paint(x,y,(0,200,255))
        for x,y in ((1230,200),(1270,200),(1230,240),(1270,240)): paint(x,y,(0,0,255))
        for x,y in ((3,3),(4,3),(5,3),(4,4)):
            paint(board.LEFT+x*40+20,board.TOP+y*40+20,(0,0,255))
        with mock.patch('play_png.decode',return_value=(1920,1080,3,rows)):
            self.assertEqual(board.observe('synthetic.png')['state'],'play')
        self.assertIsNone(board.colour((24,36,70)))
        self.assertEqual(board.colour((0,200,255)),'cyan')
    def test_time_warp_tiles_and_brightened_cells_are_occupied_empty_cells_are_not(self):
        # Sampled from the C1 run's 169-sustain_rotated.png.
        self.assertEqual(board.colour((48, 98, 48)), 'tile')
        self.assertEqual(board.colour((227, 209, 145)), 'pale')
        for empty in ((20, 21, 22), (41, 45, 53), (24, 28, 40)):
            self.assertIsNone(board.colour(empty))
        self.assertEqual(board.colour((191, 0, 67)), 'red')

    def test_a_long_title_summary_is_the_mode_complete_and_a_short_one_game_over(self):
        def summary(title_width, tops):
            rows = [bytearray(1920*3) for _ in range(1080)]
            for index, top in enumerate(tops):
                width = title_width if index == 0 else 120
                for y in range(top, top + 18):
                    for x in range(960 - width // 2, 960 + width // 2, 6):
                        rows[y][x*3:x*3+3] = b'\xdd\xdd\xdd'
            return (1920, 1080, 3, rows)
        cases = [(366, (399, 525, 609, 693), 'complete'),  # TIME ATTACK COMPLETE
                 (180, (300, 420, 500, 580), 'game-over'),  # GAME OVER, other positions
                 (366, (399, 410, 609, 693), 'unknown')]    # lines run together: not a summary
        for width, tops, state in cases:
            with self.subTest(state=state), mock.patch('play_png.decode',
                                                       return_value=summary(width, tops)):
                self.assertEqual(board.observe('end.png')['state'], state)

    def end_frame(self, summary=True, sinking=False, gap_text=False):
        rows = [bytearray(1920*3) for _ in range(1080)]
        def line(y, x0=900, x1=1020):
            for x in range(x0, x1, 6): rows[y][x*3:x*3+3] = b'\xdd\xdd\xdd'
        if summary:
            for top in board.SUMMARY_LINES:
                for y in range(top, top+18, 3): line(y)
        if gap_text: line(board.SUMMARY_GAPS[0])
        if sinking:
            for y in range(990, 1080): line(y, 780, 1140)
        return (1920, 1080, 3, rows)
    def test_game_over_summary_and_sinking_board_end_the_game(self):
        cases = [(dict(), 'game-over'), (dict(summary=False, sinking=True), 'game-over'),
                 (dict(gap_text=True), 'unknown'), (dict(summary=False), 'unknown')]
        for options, state in cases:
            with self.subTest(options=options), mock.patch(
                    'play_png.decode', return_value=self.end_frame(**options)):
                self.assertEqual(board.observe('end.png')['state'], state)
