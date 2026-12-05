"""Records the README hero GIF's session, all real (docs/waves/README-GIF.md): the psxrs launcher's
library, each game's card Build (the build itself) and Play, and the game window into real play,
Tetris Forever (PS5) then Neptunia (PS4).

    py scripts/readme/record.py <capture dir> --dist <dist\\psxrs> --packages <target\\packages>

The launcher saves its own frames (`psxrs.exe --record`, 12 a second) and is driven through its
AccessKit tree with UI Automation (uia.ps1); the games are driven over their control pipe with the
steps of their scenarios in scripts/scenarios.toml, and their retained frames are taken over the
same pipe (`game-shot`). No mouse or keyboard is used and no window is copied from the screen: the
owner's session may be disconnected, where PrintWindow returns black.

The capture dir (build/README-GIF) gets data/ (the launcher's library: PSXRS_DATA_DIR, so the
games' title storage too), save/ (PSXRS_SAVE_DIR), out/ (the launcher's build location), cache/
(the lift object cache: a first build), raw/launcher (frames + frames.times), raw/<game> (the same),
shots/ (the scenario's named shots), raw/events.jsonl (unix time, event, control rectangle in the
launcher's frame). The sources are read from <packages>/<name>/manifest.json; nothing is written
there. Games run on PCI bus 04 (PSXRS_GPU_BUS).
"""
import argparse
import json
import os
import subprocess
import sys
import threading
import time
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import play_control  # noqa: E402
import play_steps  # noqa: E402
from readme import win32  # noqa: E402

BELOW_NORMAL = getattr(subprocess, 'BELOW_NORMAL_PRIORITY_CLASS', 0)
NO_WINDOW = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
WINDOW = dict(x=0, y=0, width=1024, height=600, maximized=False)
# The scenario, the shot from which game frames are taken 12 a second (2 before), and how many
# seconds of play follow it.
GAMES = [
    dict(key='tetris', package='tetris-slots', scenario='tetris-play', fast='setup', play=35),
    dict(key='neptunia', package='neptunia-slots', scenario='neptunia-play', fast='tutorial',
         play=45),
]


def steps_of(scenario):
    with open(HERE.parent / 'scenarios.toml', 'rb') as stream:
        return play_steps.expand(tomllib.load(stream)[scenario]['steps'])


def settings(library, out):
    """The launcher's own settings for the recording: the build location, the build output
    shown, the window's size (16:9 is not possible: the session's screen is 1024 wide)."""
    library.update(outputRoot=out.as_posix(), jobs=os.cpu_count(), accentColor='blue',
                   colorMode='dark', window=dict(WINDOW))
    library['consolePanel'] = dict(floating=False, side='bottom', size=150, visible=True)
    return library


class Uia:
    def __init__(self, pid):
        self.proc = subprocess.Popen(
            ['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
             str(HERE / 'uia.ps1'), '-ProcId', str(pid)], stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, encoding='utf-8', creationflags=NO_WINDOW)

    def ask(self, line):
        self.proc.stdin.write(line + '\n')
        self.proc.stdin.flush()
        return json.loads(self.proc.stdout.readline())

    def wait(self, name, timeout, enabled=True):
        until = time.monotonic() + timeout
        while time.monotonic() < until:
            found = self.ask('find ' + name)
            if found.get('found') and (found['enabled'] or not enabled):
                return found
            time.sleep(0.5)
        raise SystemExit('no %r within %d s' % (name, timeout))

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(10)


class GameFrames(threading.Thread):
    """The game's retained frames over its pipe: `rate` a second, numbered, with unix times."""

    def __init__(self, pid, folder, lock):
        super().__init__(daemon=True)
        self.pid, self.folder, self.lock, self.rate = pid, folder, lock, 2.0
        self.stop = threading.Event()
        folder.mkdir(parents=True, exist_ok=True)

    def run(self):
        index = 0
        with open(self.folder / 'frames.times', 'a') as times:
            while not self.stop.is_set():
                start = time.time()
                path = self.folder / ('%05d.png' % index)
                try:
                    with self.lock:
                        reply = play_control.pipe(self.pid, 'game-shot %s' % path, 10).strip()
                except (OSError, TimeoutError) as error:
                    reply = 'error %s' % error
                if path.is_file() and not reply.startswith('error'):
                    times.write('%05d\t%.3f\n' % (index, (start + time.time()) / 2))
                    times.flush()
                    index += 1
                self.stop.wait(max(0.0, start + 1 / self.rate - time.time()))


class Session:
    def __init__(self, cap, dist, packages, take='raw'):
        self.cap, self.dist, self.raw = cap, dist, cap / take
        for sub in (take, 'shots', 'save', 'data', 'out', 'cache'):
            (cap / sub).mkdir(parents=True, exist_ok=True)
        self.env = dict(os.environ, PSXRS_GPU_BUS='04', PSXRS_SAVE_DIR=str(cap / 'save'),
                        PSXRS_DATA_DIR=str(cap / 'data'), CARGO_TARGET_DIR=str(cap / 'cache'))
        self.library = cap / 'data' / 'library.json'
        self.sources = {g['key']: json.loads((packages / g['package'] / 'manifest.json')
                                             .read_text(encoding='utf-8'))['source']
                        for g in GAMES}
        self.events = open(self.raw / 'events.jsonl', 'a')

    def note(self, ev, **values):
        values.update(unix=round(time.time(), 3), ev=ev)
        self.events.write(json.dumps(values) + '\n')
        self.events.flush()
        print(time.strftime('%H:%M:%S'), ev, values.get('name', ''), flush=True)

    def launcher(self, *args):
        proc = subprocess.Popen([str(self.dist / 'psxrs.exe'), *args], env=self.env,
                                cwd=self.cap, creationflags=BELOW_NORMAL)
        hwnd = win32.wait_window(proc.pid, 30)
        time.sleep(2.0)  # the window settles (its title bar is taken over)
        return proc, hwnd, Uia(proc.pid)

    def quit_launcher(self, proc, hwnd, uia):
        uia.close()
        win32.close_window((win32.windows_of(proc.pid) or [hwnd])[0])
        try:
            proc.wait(30)
        except subprocess.TimeoutExpired:
            self.note('launcher did not close; ended by PID', pid=proc.pid)
            win32.end_process(proc.pid)

    def read_library(self):
        return json.loads(self.library.read_text(encoding='utf-8'))

    def write_library(self, library):
        self.library.write_text(json.dumps(library, indent=4, ensure_ascii=False),
                                encoding='utf-8')

    def add_games(self):
        """Before the recording: each game added through the Add game window, as the owner would."""
        lib = self.read_library() if self.library.is_file() else dict(
            schema=1, games=[], viewMode=0, coverWidth=180, showBackground=True, psxrsBuild='')
        self.write_library(settings(lib, self.cap / 'out'))
        for game in GAMES:
            have = [g.get('source') for g in self.read_library()['games']]
            source = self.sources[game['key']]
            if any(Path(h) == Path(source) for h in have if h):
                continue
            # --record draws the Add game window inside the main one, in its AccessKit tree
            # (a dialog of its own has none); these frames are not used
            proc, hwnd, uia = self.launcher('--record', str(self.cap / 'setup' / game['key']),
                                            '--show-add', source)
            # the third "Add game": the window's footer button (after the strip's button and the
            # window's title)
            uia.wait('Close Add game', 60)
            uia.wait('Add game#2', 60)
            time.sleep(3.0)  # psxrs-build info fills the card
            self.note('add', name=game['key'], reply=uia.ask('invoke Add game#2'))
            time.sleep(2.0)
            self.quit_launcher(proc, hwnd, uia)
        lib = self.read_library()
        self.write_library(settings(lib, self.cap / 'out'))
        return {g['key']: next(e['title'] for e in lib['games']
                               if Path(e['source']) == Path(self.sources[g['key']]))
                for g in GAMES}

    def click(self, uia, launcher, name, ev):
        """Invokes a control; its rectangle is noted in the launcher frame's pixels (the client
        area's origin is read each time: it moves once the title bar is taken over)."""
        x, y = win32.client_origin(win32.windows_of(launcher.pid)[0])
        found = uia.ask('invoke ' + name)
        if 'error' in found:
            raise SystemExit('%s: %s' % (name, found['error']))
        r = found['rect']
        self.note(ev, name=name, at=found['at'], rect=[r[0] - x, r[1] - y, r[2] - x, r[3] - y])

    def play(self, launcher, uia, game, title):
        before = {pid for pid, _ in win32.children(launcher.pid)}
        self.click(uia, launcher, 'Play ' + title, 'play')
        pid = win32.wait_child(launcher.pid, before, 60)
        play_control.pipe(pid, 'status', 60)
        self.note('player', name=game['key'], pid=pid)
        lock = threading.Lock()
        frames = GameFrames(pid, self.raw / game['key'], lock)
        frames.start()
        fast = None
        for index, (step, settle) in enumerate(steps_of(game['scenario'])):
            if fast and time.monotonic() - fast > game['play']:
                break
            word, _, rest = step.partition(' ')
            if word == 'wait':
                settle += float(rest)
            elif word == 'shot':
                path = self.cap / 'shots' / ('%s-%03d-%s.png' % (
                    game['key'], index, play_steps.shot_file(rest)))
                with lock:
                    play_control.pipe(pid, 'game-shot %s' % path, 20)
                self.note('shot', name=game['key'], shot=rest)
                if rest == game['fast']:
                    frames.rate, fast = 12.0, time.monotonic()
            else:
                with lock:
                    reply = play_control.pipe(pid, step, 10).strip()
                self.note('step', name=game['key'], step=step, reply=reply[:80])
            time.sleep(settle)
        frames.stop.set()
        frames.join(30)
        with lock:
            self.note('quit', name=game['key'], reply=play_control.pipe(pid, 'quit', 10).strip())
        if not win32.wait_gone(pid, 30):
            self.note('player did not quit; ended by PID', pid=pid)
            win32.end_process(pid)

    def record(self, titles, games):
        launcher, hwnd, uia = self.launcher('--record', str(self.raw / 'launcher'))
        self.note('recording', pid=launcher.pid)
        time.sleep(4.0)
        for game in [g for g in GAMES if g['key'] in games]:
            title = titles[game['key']]
            if not uia.ask('find Play ' + title).get('found'):  # a take after its build plays
                self.click(uia, launcher, 'Build ' + title, 'build')
                uia.wait('Play ' + title, 3600)
                self.note('built', name=game['key'])
            time.sleep(3.0)
            self.play(launcher, uia, game, title)
            time.sleep(4.0)
        self.quit_launcher(launcher, hwnd, uia)
        self.note('closed')


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument('cap', type=Path)
    ap.add_argument('--dist', type=Path, required=True)
    ap.add_argument('--packages', type=Path, required=True)
    ap.add_argument('--take', default='raw', help='the folder this recording goes in (a retake '
                    'of one game after the builds: --take raw2 --games tetris)')
    ap.add_argument('--games', default=','.join(g['key'] for g in GAMES))
    a = ap.parse_args(argv)
    cap = a.cap.resolve()
    if (cap / a.take / 'launcher').exists():
        raise SystemExit('%s exists: an earlier recording; move it away first' % (cap / a.take))
    session = Session(cap, a.dist.resolve(), a.packages.resolve(), a.take)
    titles = session.add_games()
    session.note('titles', titles=titles)
    session.record(titles, a.games.split(','))
    return 0


if __name__ == '__main__':
    sys.exit(main())
