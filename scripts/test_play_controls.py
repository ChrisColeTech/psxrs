"""CPU-only command/state fixtures: no process, control pipe, window or GPU."""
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
import play_lift_run
import play_observe


class Run:
    def __init__(self, folder, replies=None):
        self.folder, self.t, self.frames = folder, 0, 0
        self.commands, self.events = [], []
        self.replies = replies or {}
    def now(self): return self.t
    def check(self): self.t += .1; self.frames += 1
    def wait(self, seconds): self.t += seconds
    def note(self, **event): self.events.append(event)
    def capture(self, name):
        self.t += .1
        path = self.folder / ('%d-%s.png' % (len(self.events), name))
        path.touch()
        return path, {}
    def control(self, command):
        self.commands.append(command)
        verb = command.split()[0]
        return self.replies.get(verb, ('pressed ' if verb == 'press' else 'released ') + command)


class Observer:
    def __init__(self, rows): self.rows = iter(rows)
    def observe(self, path): return next(self.rows, dict(state='unknown'))
    ready = play_observe.Neptunia.ready
    response = play_observe.Neptunia.response


class Controls(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.folder = Path(self.temp.name)
    def controller(self, rows, replies=None):
        run = Run(self.folder, replies)
        return play_controls.Controller(run, dict(kind='neptunia'), Observer(rows))
    def test_no_circle_before_required_checkpoint(self):
        c = self.controller([])
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands, [])
        self.assertEqual(play_activity.load(self.folder)['verified_active'], [])
    def test_tutorial_not_dismissed_prevents_movement_and_active_mark(self):
        c = self.controller([dict(state='tutorial')]*4)
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands, ['press Circle~0.3', 'release Circle'])
        result = play_activity.load(self.folder)
        self.assertFalse(result['actions'][0]['observed'])
        self.assertFalse(result['input_response_verified'])
        self.assertEqual(result['verified_active'], [])
    def test_overlay_gone_without_hud_reference_is_inconclusive(self):
        gone = dict(state='unknown', overlay_gone=True)
        c = self.controller([dict(state='tutorial')]*2 + [gone]*3)
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands, ['press Circle~0.3', 'release Circle'])
        self.assertEqual(play_activity.load(self.folder)['verified_active'], [])
    def test_input_ack_without_localized_response_does_not_pass(self):
        before = dict(state='play', overlay_gone=True, checks={'move_left_before': True})
        c = self.controller([dict(state='tutorial')]*2 + [before]*4)
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        result = play_activity.load(self.folder)
        self.assertTrue(result['actions'][1]['issued'])
        self.assertFalse(result['actions'][1]['observed'])
        self.assertFalse(result['input_response_verified'])
        self.assertNotIn('press Square~0.3', c.run.commands)
    def test_verified_probe_sequence_uses_sticks_camera_attack_and_all_releases(self):
        gone = dict(state='play', overlay_gone=True, checks={'hud':True})
        rows = [dict(state='tutorial')]*2 + [gone]*2
        for kind in ('move_left','move_right','camera','attack'):
            rows += [dict(state='play',checks={kind+'_before':True}),
                     dict(state='play',checks={kind+'_after':True})]
        rows += [dict(state='game-over')]
        c = self.controller(rows)
        c.drive()
        for names in ('Circle','LLeft','LRight','RRight','Square'):
            self.assertIn('release '+names,c.run.commands)
        result = play_activity.load(self.folder)
        self.assertTrue(result['input_response_verified'])
        self.assertFalse(result['sustained_verified'])
        self.assertFalse(result['actions'][-1]['enemy_progress_observed'])
    def test_identical_localized_reference_endpoints_cannot_verify_response(self):
        check = dict(file='ignored.png',region=[0,0,.2,.2],limit=3)
        path = self.folder/'responses.json'
        path.write_text(json.dumps(dict(reviewed=True,checks={
            'hud':check,'move_left_before':check,'move_left_after':check})))
        image = (1920,1080,3,[bytes(1920*3)]*1080)
        with mock.patch('play_png.decode',return_value=image), self.assertRaises(ValueError):
            play_observe.Neptunia(dict(tutorial_reference='preserved.png', response_references=str(path)))
    def test_changed_page_label_is_not_hidden_by_broad_footer_average(self):
        base = (1920,1080,3,[bytes(1920*3)]*1080)
        spec = dict(tutorial_reference='preserved.png', response_references=str(self.folder/'absent.json'))
        with mock.patch('play_png.decode',return_value=base):
            observer = play_observe.Neptunia(spec)
        rows = list(base[3])
        x,y,w,h = play_observe.PAGE
        for row in range(int(y*1080),int((y+h)*1080)+1):
            changed = bytearray(rows[row])
            changed[int(x*1920)*3:(int((x+w)*1920)+1)*3] = bytes([10])*((int((x+w)*1920)+1-int(x*1920))*3)
            rows[row] = bytes(changed)
        with mock.patch('play_png.decode',return_value=(1920,1080,3,rows)):
            self.assertEqual(observer.observe('changed.png')['state'],'unknown')
    def test_missing_or_rejected_press_always_releases(self):
        for reply in (None, 'error: unavailable', 'ok'):
            c = self.controller([], {'press': reply})
            with self.assertRaises(play_controls.Inconclusive):
                c.pulse('move_left', 'LLeft', .8, {'capture': 'before.png'})
            self.assertEqual(c.run.commands[-1], 'release LLeft')
            self.assertFalse(c.activity.actions[0]['issued'])
    def test_release_failure_is_not_success(self):
        c = self.controller([], {'release': None})
        with self.assertRaises(play_controls.Inconclusive):
            c.pulse('attack', 'Square', .3, {'capture': 'before.png'})
        self.assertFalse(c.activity.actions[0]['observed'])
    def test_exception_during_hold_releases(self):
        c = self.controller([])
        c.run.wait = mock.Mock(side_effect=RuntimeError('ended'))
        with self.assertRaises(RuntimeError): c.pulse('camera', 'RRight', .5, {'capture': 'x'})
        self.assertEqual(c.run.commands[-1], 'release RRight')
    def test_missing_status_blocks_checkpoint_and_input(self):
        c = self.controller([dict(state='tutorial')])
        c.run.mute = True
        with self.assertRaises(play_controls.Inconclusive): c.drive()
        self.assertEqual(c.run.commands, [])
    def test_failed_original_route_never_runs_controlled_step(self):
        run = object.__new__(play_lift_run.QuietRun)
        run.folder, run.route, run.dialog = self.folder, [{}], {}
        run.controlled = {'kind': 'tetris'}
        run.process = mock.Mock(args=['fake'])
        run.note = mock.Mock(); run.land = mock.Mock()
        with mock.patch('play_screens.drive', return_value=False), mock.patch('play_steps.Run.execute') as execute:
            self.assertIn('route failed', run.execute())
            execute.assert_not_called()
    def test_named_variants_leave_original_routes_independent(self):
        scenarios = play.load_scenarios()
        self.assertEqual(scenarios['neptunia-battle']['steps'], ['watch'])
        self.assertEqual(scenarios['tetris-gameplay']['steps'], ['watch'])
        controlled = scenarios['neptunia-controlled']
        self.assertEqual(controlled['steps'], ['controlled'])
        self.assertEqual(controlled['route'], scenarios['neptunia-battle']['route'])
        controlled['route'][0]['press'] = 'changed'
        self.assertEqual(scenarios['neptunia-battle']['route'][0]['press'], 'Cross')


class Activity(unittest.TestCase):
    def test_unknown_countdown_gameover_and_unobserved_tail_are_excluded(self):
        a = play_activity.Activity()
        for t, state in [(0,'countdown'),(1,'play'),(3,'play'),(4,'unknown'),
                         (5,'play'),(7,'play'),(8,'game-over'),(9,'play'),(11,'play')]:
            a.observe(t, t, dict(state=state), 'frame.png')
        self.assertEqual(a.intervals, [[1,3],[5,7]])
        self.assertEqual(a.game_over_at, 8)
        self.assertFalse(a.result('end')['sustained_verified'])
    def test_frozen_frame_and_large_capture_gap_cannot_verify_time(self):
        a = play_activity.Activity()
        a.observe(0,1,dict(state='play'),'a')
        a.observe(2,1,dict(state='play'),'b')
        a.observe(20,2,dict(state='play'),'c')
        self.assertEqual(a.intervals, [])
    def test_whole_progress_rows_only_and_no_stale_window_fallback(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            (folder/'activity.json').write_text(json.dumps(dict(verified_active=[[5,25]])))
            (folder/'player.out.txt').write_text(''.join(
                'lift progress %d ms: tick\nlift progress graphics: 1 submits took 1 ms and 100 flips 1 ms in 10000 ms; 100 frame times: median 10.0 ms\n' % stamp
                for stamp in (10000,20000,30000)))
            measured = play_activity.progress(folder)
            self.assertEqual((measured['flips'], measured['seconds']), (100,10))
            self.assertEqual(measured['rows'][0]['end'],20)
            self.assertIsNone(play_activity.progress(folder,300,590)['fps'])
            self.assertFalse(measured['eligible_for_60fps'])
    def test_controlled_report_preserves_hashes_and_never_falls_back_to_menu_fps(self):
        import play_report
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            meta = dict(scenario='controlled', backend='lift', source='preserved', controlled={'kind':'tetris'},
                        window=[300,590], host_sha256='host-hash', image_sha256='image-hash')
            result = dict(outcome='completed', exit_code=0, seconds=240, steps_done=1, steps=1)
            (folder/'run.json').write_text(json.dumps(meta))
            (folder/'result.json').write_text(json.dumps(result))
            with mock.patch('play_sheet.sheet'):
                text = play_report.write(folder)
            report = json.loads((folder/'report.json').read_text())
            self.assertEqual(report['backend'],'lift')
            self.assertEqual(report['host_sha256'],'host-hash')
            self.assertEqual(report['image_sha256'],'image-hash')
            self.assertIsNone(report['metrics']['fps_mean'])
            self.assertIsNone(report['active_progress']['fps'])
            self.assertIn('no fallback',text)
