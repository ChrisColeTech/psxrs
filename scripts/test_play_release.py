"""A route press's release reply lost in a frame stall is sent once more (C2 run)."""
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_lift_run
from play_watch import Stop


def run(replies):
    quiet = object.__new__(play_lift_run.QuietRun)
    quiet.mute, quiet.hold = False, '~0.3'
    quiet.check, quiet.say, quiet.wait = mock.Mock(), mock.Mock(), mock.Mock()
    quiet.control = mock.Mock(side_effect=replies)
    return quiet


class Release(unittest.TestCase):
    def test_a_lost_release_reply_is_sent_once_more_with_a_longer_budget(self):
        quiet = run(['pressed Cross', None, 'released Cross'])
        quiet.press('Cross', 'title')
        calls = quiet.control.call_args_list
        self.assertEqual([c.args[0] for c in calls], ['press Cross~0.3', 'release Cross',
                                                      'release Cross'])
        self.assertEqual([c.args[1] for c in calls[1:]], [2.0, 2.0])

    def test_two_lost_or_a_rejected_release_still_stop_the_route(self):
        for replies in (['pressed Cross', None, None], ['pressed Cross', 'error: no']):
            with self.subTest(replies=replies), self.assertRaises(Stop):
                run(replies).press('Cross', 'title')

    def test_an_answered_release_is_not_sent_again(self):
        quiet = run(['pressed Cross', 'released Cross'])
        quiet.press('Cross', 'title')
        self.assertEqual(quiet.control.call_count, 2)


if __name__ == '__main__':
    unittest.main()
