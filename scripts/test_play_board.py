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
