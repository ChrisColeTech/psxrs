"""Disposable lift save restores; no device, player or shared profile."""
import hashlib
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

import play
import play_lift
import play_save


class SaveProbe(unittest.TestCase):
    def test_watch_until_prompt_then_only_pause_and_observe(self):
        scenarios = play.load_scenarios()
        route = play.expand(scenarios['fl60-watch']['steps'])
        probe = scenarios['fl60-save-probe']
        prefix = route[:route.index(('shot prompt', 0)) + 1]
        self.assertEqual(probe['backend'], 'lift')
        self.assertEqual(probe['seconds'], 720)
        self.assertEqual(play.expand(probe['steps']), prefix + [
            ('press Options~0.3', 3), ('shot pause', 5), ('shot menu', 10),
            ('shot settled-menu', 0)])


class SaveSeed(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.runs = self.root / 'build' / 'play'
        self.enterContext(mock.patch.object(play_save, 'RUNS', self.runs))
        self.enterContext(mock.patch.object(play, 'RUNS', self.runs))
        self.old = self.runs / '20261212-123456-capture'
        self.new = self.runs / '20261213-123456-restore'
        self.game = self.old / 'game'
        self.title = self.game / 'savedata' / '10000000' / 'CUSA00575'
        self.slot = self.title / 'slot'
        (self.slot / 'sce_sys').mkdir(parents=True)
        (self.slot / 'sce_sys' / 'param.sfo').write_bytes(b'metadata')
        self.save = self.slot / 'checkpoint'
        self.save.write_bytes(b'original')
        (self.title / 'empty').mkdir()
        (self.game / 'data' / 'CUSA00575').mkdir(parents=True)
        (self.game / 'psxrs.ini').write_text('never copy')
        self.marker = self.game / 'psxrs-test-run.txt'
        self.marker.write_bytes(b"A psxrs test run's folder: its settings, logs, saves and data.\n")
        (self.old / 'run.json').write_text('{"backend":"lift"}')
        (self.old / 'result.json').write_text('{"success":true,"exit_code":0}')
        self.manifest = self.root / 'manifest.json'
        self.manifest.write_text('{"backend":"lift","title_id":"CUSA00575"}')
        (self.root / play_lift.IMAGE).write_bytes(b'image')
        self.args = SimpleNamespace(save_seed=self.old.name, seconds=None, real_save=False,
                                    env=[], label='restore', source=str(self.root),
                                    exe=str(self.manifest), option=[], ab_lanes=False)
        self.scenario = dict(backend='lift', seconds=1, steps=[])

    def plan(self):
        return play_save.prepare(self.args, self.new, self.root, False)

    def refused(self):
        with self.assertRaisesRegex(SystemExit, '--save-seed'):
            self.plan()
        self.assertFalse(self.new.exists())

    def test_copy_at_spawn_has_only_private_saves_marker_and_recorded_hashes(self):
        before = hashlib.sha256(self.save.read_bytes()).hexdigest()
        relative = self.save.relative_to(self.game)

        def spawn(command, **kwargs):
            game = Path(command[-1])
            self.assertEqual(command[-2], '--test-run')
            self.assertEqual(set(p.name for p in game.iterdir()), {self.marker.name, 'savedata'})
            self.assertEqual((game / self.marker.name).read_bytes(), self.marker.read_bytes())
            copy = game / relative
            self.assertTrue((copy.parent.parent / 'empty').is_dir())
            self.assertEqual((copy.parent / 'sce_sys' / 'param.sfo').read_bytes(), b'metadata')
            self.assertEqual(copy.read_bytes(), b'original')
            self.assertFalse(copy.samefile(self.save))
            copy.write_bytes(b'changed')
            raise SystemExit('fixture stopped at spawn')

        with mock.patch('play_lift.environment', return_value={}), \
                mock.patch('play_gpu.start_check', return_value=None), \
                mock.patch('quiet_play.foreground'), mock.patch('builtins.print'), \
                mock.patch('play_lift.subprocess.Popen', side_effect=spawn), \
                mock.patch('play.time.strftime', return_value='20261213-123456'):
            with self.assertRaisesRegex(SystemExit, 'fixture stopped'):
                play.start(self.args, self.scenario, 'fixture')
        meta = json.loads((self.new / 'run.json').read_text())
        self.assertIn(self.old.name, meta['save_origin'])
        self.assertEqual(meta['save_title'], 'CUSA00575')
        self.assertEqual(meta['save_sha256'][relative.as_posix()], before)
        self.assertEqual(hashlib.sha256(self.save.read_bytes()).hexdigest(), before)

    def test_other_backends_real_saves_and_invalid_inputs_never_reach_gpu(self):
        with mock.patch('play_gpu.start_check') as check, \
                mock.patch('play_lift.environment', return_value={}):
            for backend in ('native', 'shell'):
                with self.assertRaisesRegex(SystemExit, '--save-seed'):
                    play.start(self.args, dict(self.scenario, backend=backend), 'fixture')
            self.args.real_save = True
            with self.assertRaisesRegex(SystemExit, '--real-save'):
                play.start(self.args, self.scenario, 'fixture')
            self.args.real_save = False
            self.args.label = 'escape/../../elsewhere'
            with self.assertRaisesRegex(SystemExit, '--save-seed'):
                play.start(self.args, self.scenario, 'fixture')
            check.assert_not_called()

    def test_not_arbitrary_paths_or_discovery(self):
        with self.assertRaisesRegex(SystemExit, '--save-seed'):
            play_save.prepare(self.args, self.new, self.root, True)
        for seed in ('', '..', '../' + self.old.name, str(self.old), self.old.name + ':stream',
                     'C:profile', self.old.name + '\\game', '20261212-123456-missing'):
            self.args.save_seed = seed
            self.refused()

    def test_only_matching_title_and_user(self):
        for other in (self.title.parent / 'CUSA00223', self.title.parent.parent / '00000001'):
            other.mkdir()
            self.refused()
            other.rmdir()
        for title in ('CUSA00223', '../data', '', 'CUSA00575:bad'):
            self.manifest.write_text(json.dumps(dict(backend='lift', title_id=title)))
            self.refused()

    def test_reject_incomplete_failed_unmarked_and_metadata_only(self):
        result = self.old / 'result.json'
        for path in (result, self.marker, self.save):
            original = path.read_bytes()
            path.unlink()
            self.refused()
            path.write_bytes(b'')
            self.refused()
            path.write_bytes(original)
        result.write_text('{"success":false,"exit_code":1}')
        self.refused()

    def test_hardlinks_and_reparse_points(self):
        linked = self.slot / 'link'
        linked.hardlink_to(self.save)
        self.refused()
        linked.unlink()
        original = Path.lstat

        def attributes(path):
            if path == self.title:
                return SimpleNamespace(st_file_attributes=0x400)
            return original(path)

        with mock.patch.object(Path, 'lstat', attributes):
            self.refused()

    def test_directory_link(self):
        link = self.slot / 'link'
        if os.name == 'nt':
            subprocess.run(['cmd', '/d', '/c', 'mklink', '/J', link, self.game / 'data'],
                           capture_output=True, check=True)
            self.addCleanup(link.rmdir)
        else:
            link.symlink_to(self.game / 'data', target_is_directory=True)
        self.refused()

    def test_no_overwrite_or_marker_on_copy_failure(self):
        plan = self.plan()
        self.new.mkdir()
        self.save.write_bytes(b'changed after validation')
        with self.assertRaisesRegex(SystemExit, 'changed during copy'):
            play_save.restore(plan, self.new)
        self.assertFalse((self.new / 'game' / self.marker.name).exists())
        with self.assertRaisesRegex(SystemExit, '--save-seed'):
            play_save.restore(self.plan(), self.new)
