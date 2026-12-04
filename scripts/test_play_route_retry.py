"""One retry of a route press that left its screen showing (C1 run: an acknowledged menu
Square the game never took). Recorded scores only; no player."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play
import play_screens
from test_play import FakeRun, tetris_scores

WAITS = 31  # captures that fill the library's 60 s wait (0.5 s capture + 1.5 s look)


def route():
    return play.load_scenarios()['tetris-gameplay']['route'][:3]  # title, menu, library


def scores(*parts):
    return [tetris_scores(name) for name, count in parts for _ in range(count)]


class Retry(unittest.TestCase):
    def test_a_press_that_left_its_screen_is_retried_once_and_recorded(self):
        run = FakeRun(scores(('title', 2), ('menu', 2), ('menu', WAITS), ('menu', 2),
                             ('library', 2)))
        self.assertTrue(play_screens.drive(run, route(), {}))
        self.assertEqual([button for button, _ in run.done], ['Cross', 'Square', 'Square',
                                                               'Cross'])
        retries = run.route_result['retries']
        self.assertEqual([(r['step'], r['screen'], r['waited_for']) for r in retries],
                         [(1, 'menu', 'library')])
        self.assertGreater(retries[0]['t'], 60)
        self.assertTrue(any(text.startswith('RETRY PRESS Square') for text in run.said))

    def test_a_second_miss_after_the_retry_stops_the_route(self):
        run = FakeRun(scores(('title', 2), ('menu', 2), ('menu', WAITS), ('menu', 2),
                             ('menu', WAITS)))
        self.assertFalse(play_screens.drive(run, route(), {}))
        self.assertEqual([button for button, _ in run.done], ['Cross', 'Square', 'Square'])
        self.assertEqual(len(run.route_result['retries']), 1)
        self.assertEqual(run.route_result['verdict'], 'failed')

    def test_no_retry_unless_the_earlier_screen_still_shows_twice(self):
        run = FakeRun(scores(('title', 2), ('menu', 2), ('page', WAITS), ('page', 12)))
        self.assertFalse(play_screens.drive(run, route(), {}))
        self.assertEqual([button for button, _ in run.done], ['Cross', 'Square'])
        self.assertEqual(run.route_result['retries'], [])
        self.assertIn('library did not come', run.route_result['reason'])

    def test_the_first_screen_is_never_retried(self):
        run = FakeRun(scores(('menu', 40)))
        self.assertFalse(play_screens.drive(run, route(), {}))
        self.assertEqual(run.done, [])


if __name__ == '__main__':
    unittest.main()
