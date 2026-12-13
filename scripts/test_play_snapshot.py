"""Synthetic four-file portability probes. Never open a device or real save."""
import hashlib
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
import play_snapshot


class Snapshot(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name).resolve()
        self.root = self.base / 'private' / 'game'
        slot = self.root / 'savedata/10000000/CUSA00575/infamousssUser0'
        (slot / 'sce_sys').mkdir(parents=True)
        self.data = slot / 'dis.dat'
        self.marker = self.root / 'psxrs-test-run.txt'
        self.data.write_bytes(b'd' * 131072)
        (slot / 'sce_sys/icon0.png').write_bytes(b'i' * 25898)
        (slot / 'sce_sys/param.sfo').write_bytes(b'p' * 1596)
        self.marker.write_bytes(play_save.TEXT)
        self.source = self.base / 'package'
        self.source.mkdir()
        self.manifest = self.source / 'manifest.json'
        self.manifest.write_text('{"backend":"lift","title_id":"CUSA00575"}')
        (self.source / play_lift.IMAGE).write_bytes(b'image')
        self.runs = self.base / 'build/play'
        self.new = self.runs / '20261213-120000-restore'
        for module in (play, play_save):
            self.enterContext(mock.patch.object(module, 'RUNS', self.runs))
        self.route = play.load_scenarios()['fl60-restore-probe']
        self.args = SimpleNamespace(save_snapshot=str(self.root), snapshot_sha256=self.digest(),
                                    save_seed=None, seconds=None, real_save=False, env=[],
                                    label='restore', source=str(self.source),
                                    exe=str(self.manifest),
                                    option=[], ab_lanes=False)

    def digest(self):
        records = [p.relative_to(self.root).as_posix().encode() + b'\0'
                   + hashlib.sha256(p.read_bytes()).digest()
                   for p in self.root.rglob('*') if p.is_file()]
        return hashlib.sha256(b''.join(sorted(records))).hexdigest()

    def plan(self):
        return play_snapshot.prepare(self.args, self.new, self.source, False)

    def refused(self, backend='lift'):
        with mock.patch('play_lift.environment', return_value={}), \
                mock.patch('play_gpu.start_check') as check, \
                mock.patch('play_lift.subprocess.Popen') as spawn:
            with self.assertRaisesRegex(SystemExit, 'snapshot|real-save'):
                play.start(self.args, dict(self.route, backend=backend), 'fl60-restore-probe')
            check.assert_not_called()
            spawn.assert_not_called()

    def test_only_pinned_disposable_copy_reaches_player(self):
        expected = self.args.snapshot_sha256
        self.args.snapshot_sha256 = expected.upper()

        def spawn(command, **kwargs):
            target = self.new / 'game'
            self.assertEqual(command[-2:], ['--test-run', str(target)])
            play_snapshot.verify(target, expected)
            for path in self.root.rglob('*'):
                if path.is_file():
                    self.assertFalse(path.samefile(target / path.relative_to(self.root)))
            (target / self.data.relative_to(self.root)).write_bytes(b'changed by player')
            raise SystemExit('stop at spawn')

        with mock.patch('play_lift.environment', return_value={}), \
                mock.patch('play_gpu.start_check', return_value=None), \
                mock.patch('quiet_play.foreground'), mock.patch('builtins.print'), \
                mock.patch('play.time.strftime', return_value='20261213-120000'), \
                mock.patch('play_lift.subprocess.Popen', side_effect=spawn):
            with self.assertRaisesRegex(SystemExit, 'stop at spawn'):
                play.start(self.args, self.route, 'fl60-restore-probe')
        self.assertEqual(self.digest(), expected)
        self.assertEqual(play_save.metadata(self.new / 'run.json')['snapshot_sha256'], expected)
        self.assertFalse((self.root.parent / 'result.json').exists())

    def test_pair_backend_seed_and_discovery_restrictions(self):
        for backend in ('shell', 'native'):
            self.refused(backend)
        with self.assertRaises(ValueError):
            play_snapshot.prepare(self.args, self.new, self.source, True)
        for overrides in (dict(save_snapshot=None), dict(snapshot_sha256=None),
                          dict(save_snapshot=None, snapshot_sha256=None),
                          dict(save_seed='20261212-120000-other'), dict(real_save=True),
                          dict(label='../escape')):
            with mock.patch.dict(vars(self.args), overrides):
                self.refused()
        for digest in ('', 'a' * 63, 'g' * 64, '0' * 64, self.digest() + '\n'):
            self.args.snapshot_sha256 = digest
            self.refused()

    def test_exact_marker_title_size_and_names_even_if_rehashed(self):
        for extra in (self.root / 'log', self.data.parent / 'extra'):
            extra.write_bytes(b'')
            self.args.snapshot_sha256 = self.digest()
            self.refused()
            extra.unlink()
        (self.root / 'empty').mkdir()
        self.args.snapshot_sha256 = self.digest()
        self.refused()
        (self.root / 'empty').rmdir()
        for path in (self.marker, self.data):
            original = path.read_bytes()
            for content in (b'', b'x' * len(original)) if path == self.marker else (b'd',):
                path.write_bytes(content)
                self.args.snapshot_sha256 = self.digest()
                self.refused()
            path.write_bytes(original)
        self.args.snapshot_sha256 = self.digest()
        self.manifest.write_text('{"backend":"lift","title_id":"CUSA00223"}')
        self.refused()

    def test_traversal_hardlink_and_linked_ancestor(self):
        for path in ('game', str(self.root / '..' / 'game'), str(self.base.anchor)):
            with mock.patch.object(self.args, 'save_snapshot', path):
                self.refused()
        link = self.base / 'external'
        link.hardlink_to(self.data)
        self.refused()
        link.unlink()
        if os.name == 'nt':
            subprocess.run(['cmd', '/d', '/c', 'mklink', '/J', link, self.root.parent],
                           capture_output=True, check=True)
            self.addCleanup(link.rmdir)
        else:
            link.symlink_to(self.root.parent, target_is_directory=True)
        self.args.save_snapshot = str(link / 'game')
        self.refused()

    def test_missing_file_and_wrong_slot_are_not_valid_even_with_matching_hash(self):
        icon = self.data.parent / 'sce_sys' / 'icon0.png'
        content = icon.read_bytes()
        icon.unlink()
        self.args.snapshot_sha256 = self.digest()
        self.refused()
        icon.write_bytes(content)
        self.data.parent.rename(self.data.parent.with_name('infamousssUser1'))
        self.args.snapshot_sha256 = self.digest()
        self.refused()

    def test_existing_or_redirected_destination_is_refused_before_copy(self):
        self.new.mkdir(parents=True)
        with self.assertRaises(ValueError):
            self.plan()
        self.new.rmdir()
        self.runs.rmdir()
        if os.name == 'nt':
            subprocess.run(['cmd', '/d', '/c', 'mklink', '/J', self.runs, self.root],
                           capture_output=True, check=True)
            self.addCleanup(self.runs.rmdir)
        else:
            self.runs.symlink_to(self.root, target_is_directory=True)
        self.refused()
        self.assertEqual(self.digest(), self.args.snapshot_sha256)

    def test_changed_source_and_destination_do_not_pass_final_check(self):
        plan = self.plan()
        self.new.mkdir(parents=True)
        original = play_save.restore

        def corrupt(seed, folder):
            meta = original(seed, folder)
            (folder / 'game' / play_save.MARKER).unlink()
            return meta

        with mock.patch('play_save.restore', side_effect=corrupt):
            with self.assertRaisesRegex(ValueError, 'incomplete'):
                plan.restore()
        other = self.runs / '20261213-120001-restore'
        plan = play_snapshot.prepare(self.args, other, self.source, False)
        other.mkdir()
        self.data.write_bytes(b'x' * 131072)
        with self.assertRaisesRegex(ValueError, 'SHA256 mismatch'):
            plan.restore()
        self.assertFalse((other / 'game').exists())
