"""GPU workload classification from synthetic image/parent records; no process/device queries."""
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play_gpu

LAUNCHER = r'C:\Users\owner\nxrs\dist\nxrs\nxrs.exe'
BUILDER = r'D:\Projects\RecompLauncherEngine\dist\nxrs\nxrs-build.exe'
CONSOLE = r'C:\WINDOWS\system32\conhost.exe'
OTHER_BUS = '00000000:02:00.0'


class BuildConsole(unittest.TestCase):
    def family(self):
        return {20932: (1, LAUNCHER), 24948: (20932, BUILDER), 39616: (24948, CONSOLE)}

    def test_reported_launcher_compiler_console_is_not_a_game_workload(self):
        family = self.family()
        for bus in (play_gpu.BUS, OTHER_BUS):
            rows = [(bus, pid, path) for pid, (_, path) in family.items()]
            with self.subTest(bus=bus):
                self.assertEqual(play_gpu.busy(rows, family), [])

    def test_console_may_have_a_continuous_compiler_chain(self):
        family = self.family()
        family[30000] = (24948, r'D:\Tools\clang.exe')
        family[39616] = (30000, CONSOLE.lower())
        self.assertIsNone(play_gpu.verdict(20932, LAUNCHER, family))
        self.assertIsNone(play_gpu.verdict(39616, CONSOLE.lower(), family))

    def test_real_game_plus_compiler_is_refused_on_the_granted_card_only(self):
        for parent in (20932, 24948):
            family = self.family()
            family[40000] = (parent, r'P:\Games\other\game.exe')
            for bus, count in ((play_gpu.BUS, 2), (OTHER_BUS, 0)):
                with self.subTest(parent=parent, bus=bus):
                    rows = [(bus, 20932, LAUNCHER), (bus, 40000, family[40000][1])]
                    conflicts = play_gpu.busy(rows, family)
                    self.assertEqual(len(conflicts), count)
                    if count:
                        self.assertIn('40000', conflicts[0])
                        self.assertNotIn('39616', conflicts[0])

    def test_unknown_children_of_builder_or_launcher_are_not_exempt(self):
        for parent in (20932, 24948):
            for image in ('', 'unknown.exe', r'C:\Other\unknown.exe'):
                family = self.family()
                family[40000] = (parent, image)
                with self.subTest(parent=parent, image=image):
                    self.assertIsNotNone(play_gpu.verdict(40000, image, family))
                    self.assertIn('40000', play_gpu.verdict(20932, LAUNCHER, family))

    def test_console_without_recognized_build_ancestry_is_refused(self):
        for family in ({39616: (1, CONSOLE)},
                       {20932: (1, LAUNCHER), 39616: (20932, CONSOLE)},
                       {24948: (1, BUILDER), 39616: (24948, CONSOLE)},
                       {39616: (24948, CONSOLE)}):
            with self.subTest(family=family):
                self.assertIsNotNone(play_gpu.verdict(39616, CONSOLE, family))

    def test_console_below_game_or_unknown_intermediary_is_refused(self):
        for image in (r'P:\Games\other\game.exe', '', r'C:\Other\unknown.exe'):
            family = self.family()
            family[30000] = (24948, image)
            family[39616] = (30000, CONSOLE)
            with self.subTest(image=image):
                self.assertIsNotNone(play_gpu.verdict(39616, CONSOLE, family))
                self.assertIn('39616', play_gpu.verdict(20932, LAUNCHER, family))

    def test_unreadable_or_non_system_console_image_is_not_exempt(self):
        for image in ('conhost.exe', '', r'C:\Other\conhost.exe',
                      r'C:\WINDOWS\system32\conhost.exe.copy'):
            family = self.family()
            family[39616] = (24948, image)
            with self.subTest(image=image):
                self.assertIsNotNone(play_gpu.verdict(39616, image, family))
                self.assertIn('39616', play_gpu.verdict(20932, LAUNCHER, family))

    def test_missing_or_cyclic_ancestry_cannot_establish_build_support(self):
        for parent in (30000, 24948):
            family = self.family()
            family[24948] = (parent, BUILDER)
            self.assertIsNotNone(play_gpu.verdict(39616, CONSOLE, family))

    def test_preflight_uses_supplied_rows_and_checks_the_granted_card_only(self):
        family = self.family()
        rows = [(play_gpu.BUS, 20932, LAUNCHER), (OTHER_BUS, 39616, CONSOLE)]
        # The bus policy as Windows runs it: the Mac's arm has no bus and reads nothing.
        with mock.patch('play_gpu.MAC', False), \
                mock.patch('play_gpu.listed', side_effect=AssertionError('device query')), \
                mock.patch('play_gpu.family', side_effect=AssertionError('process query')):
            self.assertIsNone(play_gpu.start_check(lambda text: None,
                                                   reader=lambda: (rows, family)))
            for bus, refused in ((play_gpu.BUS, True), (OTHER_BUS, False)):
                game = (bus, 40000, r'P:\Games\other\game.exe')
                why = play_gpu.start_check(lambda text: None,
                                           reader=lambda: ([*rows, game], family))
                self.assertEqual(why is not None and '40000' in why, refused, why)


if __name__ == '__main__':
    unittest.main()
