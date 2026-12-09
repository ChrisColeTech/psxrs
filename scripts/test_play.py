"""Seconds-fast harness checks; no real title, window or GPU. A lift run is played against a
stand-in player: a process of this file that answers on the real control pipe."""
import argparse
import contextlib
import io
import json
import os
import struct
import subprocess
import sys
import tempfile
import threading
import time
import types
import unittest
import zlib
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import play  # noqa: E402
import play_control  # noqa: E402
import play_events  # noqa: E402
import play_host  # noqa: E402
import play_report  # noqa: E402
import play_gpu  # noqa: E402
import play_lift  # noqa: E402
import play_lift_run  # noqa: E402
import play_progress  # noqa: E402
import quiet_play  # noqa: E402


def png(path, width, height, rgb):
    raw = b''.join(b'\0' + bytes(rgb) * width for _ in range(height))
    chunk = lambda kind, data: (struct.pack('>I', len(data)) + kind + data
                                + struct.pack('>I', zlib.crc32(kind + data)))
    path.write_bytes(b'\x89PNG\r\n\x1a\n'
                     + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0))
                     + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b''))


class Steps(unittest.TestCase):
    def test_wait_repeat_and_shot_names_match_nxrs(self):
        self.assertEqual(play.expand(['press A ; 4 * 2', 'shot window shell']),
                         [('press A', 4.0), ('press A', 4.0), ('shot window shell', 0.0)])
        self.assertEqual(play.shot_file('window shell view'), 'shell_view')
        with self.assertRaises(ValueError):
            play.expand([' '])

    def test_every_scenario_is_a_truthful_route(self):
        for name, scenario in play.load_scenarios().items():
            with self.subTest(name):
                self.assertIn(scenario['backend'], ('shell', 'lift', 'native'))
                self.assertTrue(scenario['source'] and scenario['seconds'] > 0)
                if scenario['backend'] == 'native':
                    self.assertTrue(scenario['headless'])
                    self.assertEqual(scenario['steps'], [])
                    self.assertFalse(scenario.get('route'))
                    self.assertTrue(scenario['app0'])
                    continue
                low, high = scenario['window']
                self.assertLess(low, high)
                shots = {play.shot_file(step[5:]) for step, _ in play.expand(scenario['steps'])
                         if step.startswith('shot ')}
                self.assertLessEqual(set(scenario.get('checks', {})), shots)

    def test_no_play_scenario_turns_the_draw_survey_on(self):
        # the survey is on whenever its variable exists, whatever its value
        for name in ('neptunia-play', 'tetris-play', 'neptunia-profile'):
            scenario = play.load_scenarios()[name]
            self.assertFalse([value for value in scenario['env'] if 'SURVEY' in value], name)


class Events(unittest.TestCase):
    def test_expected_unavailable_is_not_an_anomaly(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'steps.jsonl'
            path.write_text('\n'.join([
                json.dumps(dict(t=1, ctl='gfx', reply='error: gfx unavailable: runtime is not active in shell backend')),
                json.dumps(dict(t=2, ctl='capture x', error='pipe closed')),
            ]), encoding='utf-8')
            events = play_events.from_steps(path)
            self.assertEqual([(event[0], event[1]) for event in events], [(2, 'control-error')])


class Report(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        (self.folder / 'run.json').write_text(json.dumps(dict(
            scenario='shell', source='game.pkg', exe='psxrs-build.exe', backend='shell',
            window=[0, 3], checks={'shell': 'centered icon'})), encoding='utf-8')
        (self.folder / 'result.json').write_text(json.dumps(dict(
            outcome='completed', exit_code=0, seconds=2.0, steps_done=3, steps=3,
            step_error=None)), encoding='utf-8')
        (self.folder / 'metrics-1.csv').write_text(
            '#backend=shell\n'
            '#seconds,frames,fps,cpu_percent,private_mb,xmon,lifecycle,input_events,focused,'
            'fullscreen,window_width,window_height,captures,touch,game_available,gpu_available\n'
            '1,0,0,2,5,0,1,4,1,0,1280,720,1,0,0,0\n'
            '2,0,0,1,6,0,0,4,0,0,1280,720,1,0,0,0\n', encoding='utf-8')
        (self.folder / 'run.log').write_text(
            '[front 1.00] screenshot: %s\n' % (self.folder / '01-shell.png'), encoding='utf-8')
        (self.folder / 'steps.jsonl').write_text(json.dumps(dict(
            t=1.0, ctl='capture %s' % (self.folder / '01-shell.png'), reply='ok')) + '\n',
            encoding='utf-8')
        png(self.folder / '01-shell.png', 64, 36, (80, 120, 160))

    def test_report_names_backend_fields_sections_and_sheet(self):
        text = play_report.write(self.folder)
        self.assertEqual(json.loads((self.folder / 'report.json').read_text(encoding='utf-8'))
                         ['sheets_status'], 'pending')
        play_report.write_sheets(self.folder)
        report = json.loads((self.folder / 'report.json').read_text(encoding='utf-8'))
        self.assertEqual(report['sheets_status'], 'complete')
        self.assertEqual(report['backend'], 'shell')
        self.assertEqual(report['metrics']['input_events'], 4)
        self.assertEqual(report['sheets'], ['sheet-1.png'])
        self.assertNotIn('Route checks', text)
        self.assertIn('## Anomaly timeline', text)
        self.assertIn('## Fault captures (--faults)', text)
        self.assertTrue((self.folder / 'sheet-1.png').is_file())


BUS, OTHER = play_gpu.BUS, '00000000:02:00.0'
LAUNCHER = r'C:\Users\o\nxrs\dist\nxrs\nxrs.exe'


def windows_bus_policy(case):
    """The bus policy (`play_gpu`) is pure and its nvidia-smi reader is faked here; the Mac's
    arm returns before it because the Mac has no bus to read. It is checked as Windows runs it,
    on either host."""
    patch = mock.patch.object(play_gpu, 'MAC', False)
    patch.start()
    case.addCleanup(patch.stop)


class MacGpu(unittest.TestCase):
    """The Mac's arm: one GPU, no bus, nothing to read; the lead sequences window runs."""

    def setUp(self):
        patch = mock.patch.multiple(play_gpu, MAC=True, BUS=BUS, LOG_BUS='PCI bus 04')
        patch.start()
        self.addCleanup(patch.stop)

    def test_the_mac_names_no_bus_reads_nothing_and_lands_by_the_log(self):
        self.assertEqual(play_gpu.use('04'), '')
        self.assertEqual((play_gpu.BUS, play_gpu.LOG_BUS), ('', 'the Mac\'s one GPU'))
        said = []

        def unread():
            raise AssertionError('the Mac has nothing to read')
        self.assertIsNone(play_gpu.start_check(said.append, reader=unread))
        self.assertIn('lead\'s sequencing', said[0])
        self.assertEqual(play_gpu.landed([], {}, 4, ''), (False, 'the log has no graphics line'))
        self.assertEqual(play_gpu.landed([], {}, 4, 'graphics: Apple M2 Ultra\n'), (True, None))
        watcher = play_gpu.Watcher(4, lambda found: None, reader=unread, every=0.01)
        watcher.start()
        self.assertIsNone(watcher.stop())
        self.assertIsNone(watcher.found)


class Gpu(unittest.TestCase):
    def setUp(self):
        windows_bus_policy(self)

    def test_only_games_tests_and_the_launchers_children_make_gpu_1_busy(self):
        family = {10: (1, LAUNCHER), 11: (10, r'P:\Games\x\game.exe'),
                  12: (10, r'C:\nxrs\nxrs-build.exe'), 20: (1, LAUNCHER),
                  21: (20, r'C:\nxrs\nxrs-build-lift.exe'), 30: (1, r'C:\apps\claude.exe'),
                  40: (1, r'C:\psxrs\psxrs-build.exe'), 41: (40, r'C:\x\lift-image.exe')}
        rows = play_gpu.parse(
            '%s, 30, C:\\apps\\claude.exe\n'  # a desktop app
            '%s, 50, C:\\Users\\o\\.cargo\\bin\\cargo.exe\n'  # a build
            '%s, 20, %s\n'  # the launcher with only a build under it
            '%s, 41, C:\\x\\lift-image.exe\n'  # ours: our player's child
            '%s, 60, D:\\Projects\\shadPS4\\shadps4.exe\n'  # on the other card: not counted
            '%s, 61, D:\\Projects\\shadPS4\\shadps4.exe\n'  # a game on the granted card
            % (BUS, BUS, BUS, LAUNCHER, BUS, OTHER, BUS))
        self.assertEqual(len(play_gpu.busy(rows, family, play_gpu.descendants(40, family))), 1)
        busy = play_gpu.parse('%s, 11, P:\\Games\\x\\game.exe\n%s, 10, %s\n'
                              '%s, 70, D:\\Projects\\psxrs-x\\target\\debug\\deps\\t.exe\n'
                              '%s, 80, C:\\emu\\Ryujinx.exe\n%s, 90, [Insufficient Permissions]\n'
                              % (BUS, BUS, LAUNCHER, BUS, BUS, BUS))
        found = play_gpu.busy(busy, family)
        self.assertEqual(len(found), 5, found)
        self.assertIn('child of the nxrs launcher (10)', found[0])
        self.assertIn('child processes [11]', found[1])
        self.assertIn('cannot be read', found[4])

    def test_the_start_checks_only_the_granted_card_immediately_and_refuses_when_busy(self):
        looks, sleeps, said = iter([([(BUS, 7, r'C:\Games\g.exe')], {})]), [], []
        why = play_gpu.start_check(said.append, reader=lambda: next(looks), sleep=sleeps.append)
        self.assertEqual(sleeps, [])
        self.assertIn('PCI bus 04 is in use: 7', why)
        self.assertEqual(len(said), 1)
        free = play_gpu.start_check(said.append, reader=lambda: ([(BUS, 8, r'C:\a\b.exe')], {}),
                                    sleep=sleeps.append)
        self.assertIsNone(free)
        # Another lane's game on the other card is not ours to refuse.
        other = play_gpu.start_check(said.append,
                                     reader=lambda: ([(OTHER, 9, r'C:\Games\g.exe')], {}))
        self.assertIsNone(other)
        # A game on bus 04 is also listed on the monitor's card (bus 02): it counts on bus 04.
        shown = [(OTHER, 9, r'C:\Games\g.exe'), (BUS, 9, r'C:\Games\g.exe')]
        self.assertIn('9', play_gpu.start_check(said.append, reader=lambda: (shown, {})))

        def broken():
            raise subprocess.SubprocessError('nvidia-smi failed')
        self.assertIn('cannot be read', play_gpu.start_check(said.append, reader=broken))

    def test_bus_names_the_card_the_harness_watches_and_the_game_is_told(self):
        try:
            self.assertEqual(play_gpu.use('02'), 'PSXRS_GPU_BUS=02')
            self.assertEqual((play_gpu.BUS, play_gpu.LOG_BUS), (OTHER, 'PCI bus 02'))
            game = [(OTHER, 7, r'C:\Games\g.exe')]
            self.assertIn('PCI bus 02 is in use: 7',
                          play_gpu.start_check(lambda line: None, reader=lambda: (game, {})))
            self.assertIsNone(play_gpu.start_check(
                lambda line: None, reader=lambda: ([(BUS, 7, r'C:\Games\g.exe')], {})))
            family, log = {5: (4, 'x')}, 'graphics: GPU at PCI bus 02, device 00\n'
            self.assertEqual(play_gpu.landed([(OTHER, 5, 'x')], family, 4, log), (True, None))
            done, why = play_gpu.landed([], family, 4, 'graphics: GPU at PCI bus 04, device 00')
            self.assertTrue(done and 'bus 04' in why)
            # A game rendering on bus 04 is listed on the monitor's card too: not ours to refuse.
            shown = [(OTHER, 7, r'C:\Games\g.exe'), (BUS, 7, r'C:\Games\g.exe')]
            self.assertIsNone(play_gpu.start_check(lambda line: None, reader=lambda: (shown, {})))
            env = play_lift.environment({'env': []}, [play_gpu.use('02')], current={})
            self.assertEqual(env, {'PSXRS_GPU_BUS': '02'})
            for refused in ['2', 'bus 02', '004', 'zz']:
                with self.assertRaises(SystemExit):
                    play_gpu.use(refused)
        finally:
            play_gpu.use('04')
        self.assertEqual((play_gpu.BUS, play_gpu.LOG_BUS), (BUS, 'PCI bus 04'))

    def test_our_player_must_be_on_bus_04_by_its_log_and_nvidia_smi(self):
        family, log = {5: (4, r'C:\x\lift-image.exe')}, 'graphics: GPU at PCI bus 04, device 00\n'
        self.assertEqual(play_gpu.landed([(BUS, 5, 'x')], family, 4, log), (True, None))
        self.assertEqual(play_gpu.landed([], family, 4, ''), (False, 'the log has no graphics line'))
        self.assertFalse(play_gpu.landed([], family, 4, log)[0])
        done, why = play_gpu.landed([(OTHER, 5, 'x')], family, 4, log)
        self.assertTrue(done and OTHER in why)
        # Listed on the monitor's card as well as bus 04: it renders on bus 04.
        self.assertEqual(play_gpu.landed([(BUS, 5, 'x'), (OTHER, 5, 'x')], family, 4, log),
                         (True, None))
        done, why = play_gpu.landed([], family, 4, 'graphics: GPU at PCI bus 02, device 00')
        self.assertTrue(done and 'bus 02' in why)

    def test_the_watcher_answers_a_game_on_gpu_1_within_2_s(self):
        appears, answered = time.monotonic() + 0.3, []
        game = ([(BUS, 9, r'C:\Games\g.exe')], {})
        watcher = play_gpu.Watcher(4, lambda found: answered.append((time.monotonic(), found)),
                                   reader=lambda: game if time.monotonic() >= appears
                                   else ([(BUS, 4, 'ours')], {}))
        watcher.start()
        watcher.join(5)
        self.assertEqual(len(answered), 1)
        self.assertLess(answered[0][0] - appears, 2.0)
        self.assertIn('9 C:\\Games\\g.exe', watcher.found)


LOG ='''graphics: Stand-in at PCI bus 04, device 00
lift progress 10000 ms: 5 imports answered in 10000 ms
lift progress graphics: 4 submits took 3000 ms and 4 flips 20 ms in 10000 ms; 4 frame times: least 1 ms, median 800.0 ms, 95% 900 ms, most 900 ms
lift progress renderer: 100 reads 1500 ms, 50 textures 300 ms, 100 draws 30 ms
lift progress measured times: 4 submits 3000.0 ms = timers 100.0 ms + phases 2890.0 ms + tracking 9.0 ms + not timed 1.0 ms
lift progress measured timers, each without those inside it: 100 device set-ups 60.0 ms, 100 frees 30.0 ms, 300 watch looks 4.0 ms, 200 kept streams 2.0 ms
lift progress measured reads: 50 textures 400.0 MB 200.0 ms, 80 streams 900.5 MB 700.0 ms
lift progress draw buffers: 2 made, 64.0 MB, 3 ms; 1 freed, 32.0 MB, 1 ms
lift progress batches ended by: 3 end of pipe (40 draws), 1 full (50 draws)
lift progress batch times: 3 end of pipe, GPU 30 ms, waited 45 ms; 1 full, GPU 28 ms, waited 29 ms
lift progress new targets: 1 made, 0 of them in another's place, 2 ms
lift progress 20000 ms: 5 imports answered in 10000 ms
lift progress graphics: 9 submits took 9000 ms and 9 flips 20 ms in 10000 ms; 9 frame times: least 1 ms, median 100.0 ms, 95% 900 ms, most 900 ms
lift import failed: library=libSceGnmDriver reason=gpu submit: not supported yet: a blend
'''


class Progress(unittest.TestCase):
    def test_the_summary_sums_only_its_window(self):
        with tempfile.TemporaryDirectory() as directory:
            (Path(directory) / 'player.out.txt').write_text(LOG, encoding='utf-8')
            text = play_progress.summary(Path(directory), 5, 15)
            later = play_progress.summary(Path(directory), 15, 25)
        for words in ('fps 0.40: 4 flips in 10.0 s; 4 frames; submits 3.0 s',
                      'reads          100 times     1.5 s  50.0% of submits',
                      'not timed 0.001 s (0.03%)', 'timer device set-ups      100',
                      'timer watch looks         300', 'timer kept streams        200',
                      'reads textures', '400.0 MB', 'reads streams', '900.5 MB',
                      'draw buffers made 2, 64 MB', 'end of pipe 3 (40 draws), full 1 (50 draws)',
                      'end of pipe 3, GPU 0.03 s (10.00 ms each), waited 0.04 s',
                      'new targets: 1 made', '0 in the window, 1 in the whole run'):
            self.assertIn(words, text)
        self.assertIn('fps 0.90', later)
        self.assertIn('1 in the window, 1 in the whole run', later)


def pipe_commands(deadline):
    """Windows: each connection to the named pipe as (line, answer)."""
    import _winapi
    name = r'\\.\pipe\psxrs_ctl_%d' % os.getpid()
    while time.monotonic() < deadline:
        pipe = _winapi.CreateNamedPipe(name, _winapi.PIPE_ACCESS_DUPLEX, _winapi.PIPE_WAIT,
                                       _winapi.PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, 0)
        with contextlib.suppress(OSError):
            _winapi.ConnectNamedPipe(pipe, overlapped=False)
        line = _winapi.ReadFile(pipe, 4096)[0].decode().strip()
        yield line, lambda reply: _winapi.WriteFile(pipe, reply.encode())
        _winapi.CloseHandle(pipe)


def socket_commands(folder, deadline):
    """macOS: each connection to the Unix socket the real player binds, where the harness looks
    for it (`play_control._socket_path`), as (line, answer); the reply ends at the close."""
    import socket
    path = play_control._socket_path(os.getpid(), folder)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with contextlib.suppress(FileNotFoundError):
        os.unlink(path)
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as server:
        server.bind(path)
        server.listen(4)
        try:
            while time.monotonic() < deadline:
                server.settimeout(max(deadline - time.monotonic(), 0.01))
                try:
                    connection, _ = server.accept()
                except TimeoutError:
                    return
                with connection:
                    data = b''
                    while not data.endswith(b'\n'):
                        chunk = connection.recv(4096)
                        if not chunk:
                            break
                        data += chunk
                    yield data.decode().strip(), lambda reply: connection.sendall(reply.encode())
        finally:
            with contextlib.suppress(OSError):
                os.unlink(path)


def host(folder, used_after, ignore_quit, bus):
    """The stand-in player: the graphics line, then the control endpoint until `quit`."""
    print('graphics: Stand-in at PCI bus %s, device 00' % bus, flush=True)
    count, deadline = 0, time.monotonic() + 60
    commands = pipe_commands(deadline) if os.name == 'nt' else socket_commands(folder, deadline)
    for line, answer in commands:
        reply = 'ok\n'
        if line == 'status':
            count += 1
            reply = ('focused 0\nframe 3\nfps 1.0\ntest_run %s\ntest_run_used %d\n'
                     'test_run_audio silent\n' % (folder, int(count >= used_after)))
        elif line.startswith('capture '):
            target = Path(folder) / line[8:]
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(b'stand-in')
        elif line == 'quit':
            reply = 'quitting\n'
        print(line, flush=True)
        answer(reply)
        if line == 'quit' and not ignore_quit:
            commands.close()
            return


# The first capture's request, in the host's own separator (`play_host.path`).
CAPTURE = 'capture ' + play_host.path('captures', '001-watch.png')


class Lift(unittest.TestCase):
    """play_lift.start against the stand-in player, with GPU 1 and nvidia-smi faked."""

    def setUp(self):
        windows_bus_policy(self)
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        (self.root / 'package').mkdir()
        image = self.root / 'package' / play_host.image('lift-image')
        image.write_bytes(b'image')
        (self.root / play_host.program('psxrs-build')).write_bytes(b'host')
        self.scenario = dict(backend='lift', seconds=3, window=[0, 3], steps=['watch'],
                             env=['PSXRS_LIFT_PROGRESS=1'], image_sha256=play_lift.sha256(image))
        self.pid, self.intruder = None, None

    def gpu(self, busy_start=None, bus=BUS):
        def look():
            rows = [(bus, self.pid, 'ours')]
            if self.intruder and time.monotonic() >= self.intruder:
                rows.append((BUS, 99, r'C:\Games\g.exe'))
            return rows, {}
        return types.SimpleNamespace(
            BUS=BUS, look=look, memory=lambda: '1 MiB, 0 %',
            start_check=lambda say: busy_start,
            Watcher=lambda pid, answer: play_gpu.Watcher(pid, answer, reader=look, every=0.2))

    def start(self, gpu, used_after=10**9, ignore_quit=False, bus='04', env=None):
        folder = self.root / 'run'
        started = subprocess.Popen

        def popen(arguments, **options):
            self.assertEqual(arguments[1:4], ['play', str(self.root / 'package'), '--test-run'])
            self.assertEqual(options['creationflags'], quiet_play.FLAGS)
            self.environment = options['env']
            process = started([sys.executable, __file__, 'host', arguments[4], str(used_after),
                               str(int(ignore_quit)), bus], **options)
            self.pid, self.process, self.launched = process.pid, process, time.monotonic()
            return process
        arguments = argparse.Namespace(env=[], real_save=False, seconds=None)
        text = io.StringIO()
        with mock.patch.object(subprocess, 'Popen', popen), \
                mock.patch.object(quiet_play, 'foreground', lambda: (1, 1)), \
                mock.patch.dict(os.environ, env or {}), contextlib.redirect_stdout(text):
            play_lift.start(arguments, self.scenario, 'battle', self.root / 'package',
                            self.root / play_host.program('psxrs-build'), folder, gpu=gpu)
        result = json.loads((folder / 'result.json').read_text(encoding='utf-8'))
        commands = (folder / 'player.out.txt').read_text().splitlines()
        return result, commands, text.getvalue()

    def test_a_clean_run_watches_to_its_limit_and_quits_through_the_pipe(self):
        result, commands, text = self.start(self.gpu())
        self.assertEqual((result['ended'], result['step_error'], result['exit_code']),
                         ('the time limit', None, 0))
        self.assertTrue(result['image_unchanged'])
        self.assertEqual(commands[-1], 'quit')
        self.assertIn(CAPTURE, commands)
        self.assertIn('on the granted card (PCI bus 04) by the log and nvidia-smi', text)
        self.assertEqual({key: value for key, value in self.environment.items()
                          if key.startswith('PSXRS_')}, {'PSXRS_LIFT_PROGRESS': '1'})

    def test_a_used_window_is_only_logged_and_the_run_goes_on(self):
        result, commands, text = self.start(self.gpu(), used_after=3)
        self.assertIn('test_run_used 1 focused 0 (dropped events; the run goes on)', text)
        self.assertEqual(result['ended'], 'the time limit')
        self.assertEqual(commands[-1], 'quit', 'closed anyway: the window it opened')
        self.assertEqual(result['exit_code'], 0)

    def test_a_player_that_ignores_quit_is_ended_by_its_handle_after_the_wait(self):
        with mock.patch.object(play_lift, 'QUIT_WAIT', 1.0):
            result, commands, _ = self.start(self.gpu(), ignore_quit=True)
        self.assertIn('ended by its handle', result['closed'])
        self.assertIsNotNone(self.process.poll())

    def test_a_game_appearing_on_gpu_1_quits_ours_within_2_s(self):
        self.scenario['seconds'] = 20
        self.intruder = time.monotonic() + 2.5
        result, commands, text = self.start(self.gpu())
        self.assertIn('ANOTHER GAME OR TEST ON THE GRANTED CARD: 99', result['step_error'])
        self.assertIn('card busy: quit: quitting', text)
        said = [json.loads(line) for line in (self.root / 'run' / 'steps.jsonl').read_text(
            encoding='utf-8').splitlines()]
        quit_at = next(entry['t'] for entry in said if 'card busy' in entry.get('say', ''))
        self.assertLess(self.launched + quit_at - self.intruder, 2.0)
        self.assertEqual(result['exit_code'], 0)
        self.assertIn('after the quit sent', result['closed'])

    def test_the_landing_line_names_the_granted_bus(self):
        """A `--bus 02` run said "GPU 1 (bus 04)" while it ran on bus 02 (f3-clean)."""
        try:
            play_gpu.use('02')
            result, _, text = self.start(self.gpu(bus=OTHER), bus='02')
        finally:
            play_gpu.use('04')
        self.assertEqual(result['ended'], 'the time limit')
        self.assertIn('on the granted card (PCI bus 02) by the log and nvidia-smi', text)
        self.assertNotIn('GPU 1', text)

    def test_a_player_on_another_gpu_is_quit_at_once(self):
        result, commands, _ = self.start(self.gpu(), bus='02')
        self.assertIn('NOT ON THE GRANTED CARD (PCI bus 04): the log says: graphics: Stand-in '
                      'at PCI bus 02', result['step_error'])
        self.assertNotIn(CAPTURE, commands)
        self.assertEqual(commands[-1], 'quit')

    def test_nothing_starts_while_gpu_1_is_busy_or_a_psxrs_variable_is_set(self):
        for gpu, env in ((self.gpu(busy_start='GPU 1 is in use: 7 game'), None),
                         (self.gpu(), {'PSXRS_X6_DRAW_SURVEY': '0'})):
            with self.subTest(env), self.assertRaises(SystemExit) as refused:
                self.start(gpu, env=env)
            self.assertIn('nothing was started', str(refused.exception))
            self.assertIsNone(self.pid)
            self.assertFalse((self.root / 'run').exists())


if __name__ == '__main__':
    if sys.argv[1:2] == ['host']:
        host(sys.argv[2], int(sys.argv[3]), sys.argv[4] == '1', sys.argv[5])
    else:
        unittest.main()
