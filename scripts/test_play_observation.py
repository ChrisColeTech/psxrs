"""Observation bootstrap tests: synthetic captures and fake controls only."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play
import play_activity
import play_controls
import play_observe
from test_play_controls import Run


def image(pixels):
    class Row:
        def __init__(self, y): self.y = y
        def __getitem__(self, offset): return pixels(offset//3, self.y)[offset%3]
    class Rows:
        def __getitem__(self, y): return Row(y)
    return 1920, 1080, 3, Rows()


def textured(loading=False):
    x0, y0, w, h = play_observe.LOADING_LABEL
    def pixels(x, y):
        if loading and x0 <= x/1920 < x0+w and y0 <= y/1080 < y0+h:
            return (80,80,80)
        return (50,50,50) if (x//12+y//12)%2 else (170,170,170)
    return image(pixels)


WORLD = dict(state='play', overlay_gone=True, world_candidate=True)
TUTORIAL = dict(state='tutorial')


class Observer:
    def __init__(self, rows):
        self.rows = iter(rows)
        self.ready = mock.Mock(side_effect=AssertionError('after-template gate called'))
        self.response = mock.Mock(side_effect=AssertionError('automatic effect verification called'))
    def observe(self, path): return next(self.rows, WORLD.copy())


class Observation(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name)
    def controller(self, rows=None, replies=None):
        return play_controls.Controller(Run(self.folder,replies),
            dict(kind='neptunia',mode='observation'), Observer(rows if rows is not None else
                                                           [TUTORIAL]*2 + [WORLD]*2))
    def assert_pending(self):
        result = play_activity.load(self.folder)
        self.assertEqual(result['mode'],'observation')
        self.assertEqual(result['verified_active'],[])
        self.assertEqual(result['active_interval_status'],'pending/manual-review')
        self.assertFalse(result['input_response_verified'])
        self.assertFalse(result['sustained_verified'])
        self.assertIsNone(play_activity.progress(self.folder)['fps'])
        self.assertFalse(play_activity.progress(self.folder)['eligible_for_60fps'])
        return result
    def test_missing_after_files_do_not_block_acknowledged_probes_and_post_capture(self):
        c = self.controller()
        c.drive()
        self.assertEqual(c.run.commands, [command for names,hold in
            [('Circle',.3),('LLeft',.8),('LRight',.8),('RRight',.5),('Square',.3)]
            for command in ('press %s~%g' % (names,hold),'release '+names)])
        result = self.assert_pending()
        self.assertEqual(len(result['actions']),5)
        for action in result['actions']:
            self.assertTrue(action['issued'])
            self.assertIsNone(action['observed'])
            self.assertTrue(Path(action['before']).is_file())
            self.assertTrue(Path(action['after']).is_file())
        post = [r for r in result['observations'] if 'post-probes' in r['capture']]
        self.assertGreaterEqual(post[-1]['t']-post[0]['t'],15)
        self.assertLess(c.run.now(),60)
        c.observer.ready.assert_not_called()
        c.observer.response.assert_not_called()
    def test_real_observer_constructor_does_not_load_any_response_manifest(self):
        spec = dict(kind='neptunia',mode='observation',tutorial_reference='tutorial.png',
                    loading_reference='loading.png')  # No response_references key/file at all.
        with mock.patch('play_png.decode',return_value=textured()):
            observer = play_observe.Neptunia(spec)
        self.assertEqual(observer.checks,{})
        self.assertTrue(observer.observation_only)
    def test_missing_tutorial_never_issues_input(self):
        c = self.controller([dict(state='unknown')]*200)
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands,[])
        self.assert_pending()
    def test_undismissed_tutorial_prevents_world_probes(self):
        c = self.controller([TUTORIAL]*4)
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands,['press Circle~0.3','release Circle'])
        self.assert_pending()
    def test_blank_or_loading_before_probe_is_not_allowed(self):
        for why in ('blank','loading'):
            bad = dict(state='unknown',overlay_gone=True,world_candidate=False,reason=why)
            c = self.controller([TUTORIAL]*2 + [WORLD]*2 + [bad])
            with self.assertRaises(play_controls.Inconclusive): c.drive()
            self.assertEqual(c.run.commands,['press Circle~0.3','release Circle'])
            self.assert_pending()
    def test_blank_after_action_preserves_capture_and_stops_remaining_probes(self):
        bad = dict(state='unknown',overlay_gone=True,world_candidate=False)
        c = self.controller([TUTORIAL]*2 + [WORLD]*3 + [bad])
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands[-2:],['press LLeft~0.8','release LLeft'])
        result = self.assert_pending()
        self.assertTrue(Path(result['actions'][-1]['after']).is_file())
        self.assertIsNone(result['actions'][-1]['observed'])
    def test_rejected_press_or_release_stops_and_cannot_verify_anything(self):
        for replies in ({'press':None},{'press':'error: refused'},{'release':None}):
            c = self.controller(replies=replies)
            with self.assertRaises(play_controls.Inconclusive): c.drive()
            self.assertEqual(c.run.commands,['press Circle~0.3','release Circle'])
            self.assert_pending()
    def test_outer_hard_limit_still_interrupts_post_probe_observation(self):
        c = self.controller()
        original = c.run.check
        def check():
            original()
            if c.run.now() > 15: raise RuntimeError('fake hard run limit')
        c.run.check = check
        with self.assertRaises(RuntimeError): c.drive()
        self.assertLess(c.run.now(),17)
        self.assert_pending()
    def test_observation_metrics_cannot_use_accidentally_positive_saved_intervals(self):
        (self.folder/'activity.json').write_text(json.dumps(dict(mode='observation',verified_active=[[0,30]])))
        (self.folder/'player.out.txt').write_text(
            'lift progress 20000 ms: tick\nlift progress graphics: 1 submits took 1 ms and 100 flips 1 ms in 10000 ms; 100 frame times: median 10.0 ms\n')
        self.assertIsNone(play_activity.progress(self.folder)['fps'])
    def test_observation_run_metadata_overrides_stale_success_flags_in_report_input(self):
        (self.folder/'run.json').write_text(json.dumps(dict(controlled={'mode':'observation'})))
        (self.folder/'activity.json').write_text(json.dumps(dict(mode='strict',verified_active=[[0,30]],
            input_response_verified=True,sustained_verified=True)))
        result = play_activity.load(self.folder)
        self.assertEqual(result['verified_active'],[])
        self.assertFalse(result['input_response_verified'])
        self.assertFalse(result['sustained_verified'])
    def test_strict_neptunia_and_tetris_variants_are_preserved(self):
        scenarios = play.load_scenarios()
        self.assertEqual(scenarios['neptunia-observe']['controlled']['mode'],'observation')
        self.assertNotIn('response_references',scenarios['neptunia-observe']['controlled'])
        self.assertNotIn('mode',scenarios['neptunia-controlled']['controlled'])
        self.assertEqual(scenarios['tetris-controlled']['controlled'],{'kind':'tetris'})
        self.assertEqual(scenarios['neptunia-observe']['route'],scenarios['neptunia-controlled']['route'])


class FrameGuard(unittest.TestCase):
    def test_flat_black_white_and_local_spinner_are_rejected(self):
        loading = [80]*(48*24*3)
        for rgb in ((0,0,0),(255,255,255)):
            self.assertFalse(play_observe.frame_content(image(lambda x,y: rgb),loading)['world_candidate'])
        spinner = image(lambda x,y: (255,255,255) if 930<x<990 and 510<y<570 else (0,0,0))
        self.assertFalse(play_observe.frame_content(spinner,loading)['world_candidate'])
    def test_illustrated_loading_frame_is_rejected_even_with_spatial_detail(self):
        result = play_observe.frame_content(textured(True),[80]*(48*24*3))
        self.assertEqual(result['detailed_patches'],5)
        self.assertTrue(result['loading_only'])
        self.assertFalse(result['world_candidate'])
    def test_spatial_content_is_only_an_acquisition_candidate_not_response_proof(self):
        result = play_observe.frame_content(textured(),[80]*(48*24*3))
        self.assertTrue(result['world_candidate'])
        self.assertIn('not calibrated acceptance',result['acquisition_guard'])
        self.assertNotIn('observed',result)
