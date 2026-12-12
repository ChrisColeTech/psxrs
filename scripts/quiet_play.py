"""Plays a package as a test run that leaves the owner alone (docs/waves/QUIET.md).

    py scripts/quiet_play.py <psxrs-build.exe> <package> --folder <new folder> --seconds N
        [--every S] [--watch] [--at S "press Cross~0.1"]...
    py scripts/quiet_play.py --close <pid> [--folder <its folder>]
    py scripts/quiet_play.py --send <pid> "press Cross~0.3" [--folder <its folder>]

On macOS the control socket is in the run's folder, so --close and --send need its --folder.

It starts the player without a console window at Below Normal priority, and goes on only when
the player's status says that it is a silent test run in that folder. Window use, focus and the
foreground window are only logged, never a reason to stop: a test run drops the user's keys and
mouse, and its window takes focus like any other (lead, 2026-12-04). It captures a frame every S
seconds and sends the --at commands. At the end it closes its own player. The output goes beside the
folder, as <folder>-<time>.out.txt. If this script itself is ended, the player keeps running:
close it with --close. --close only asks a test run to quit; it never ends a process.
Exit code: 0 done, 1 stopped early, 2 bad arguments.
"""
import argparse
import ctypes
import os
import subprocess
import sys
import time
from ctypes import wintypes
from pathlib import Path

import play_control
import play_host
import quiet_gpu

AT_HELP = (
    'send a control pipe command after S seconds (may be repeated). Examples: "press Cross~0.1"; '
    '"press LUp~2" pushes the left stick up all the way for 2 seconds (LUp, LDown, LLeft, LRight, '
    'and the same with R); "press R0.5/-0.25+L1~1" moves the right stick part way (x/y, -1 to 1, '
    'y up) with L1; "press L2:0.5~1" pulls L2 half way (above 0, up to 1; without its button, '
    'which is "press L2+L2:0.5~1"). ~seconds is 30 at most; without it the inputs are held, '
    'even after this script ends, until a "release" names them, such as "release L0/0" (both of '
    'the left stick\'s directions, whatever their values) or "release Cross+L2:1".')

WATCH_EVERY = 2.0
START_LIMIT = 30.0
QUIT_LIMIT = 10.0
FLAGS = getattr(subprocess, 'CREATE_NO_WINDOW', 0) | getattr(
    subprocess, 'BELOW_NORMAL_PRIORITY_CLASS', 0)


def foreground():
    """The foreground window and the process it belongs to. Only reads them."""
    if os.name != 'nt':
        # macOS has no per-process foreground-window query the harness needs here; window use
        # stays information only (`window_use`), so nothing is claimed.
        return (0, 0)
    user = ctypes.WinDLL('user32')
    user.GetForegroundWindow.restype = wintypes.HWND
    user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
    window, owner = user.GetForegroundWindow() or 0, wintypes.DWORD()
    user.GetWindowThreadProcessId(window, ctypes.byref(owner))
    return window, owner.value


def command(arguments):
    return [arguments.exe, 'play', arguments.package, '--test-run', arguments.folder]


def fields(pid, timeout=5.0, sock_dir=None):
    """The player's status as a dictionary, or None when it does not answer."""
    try:
        reply = play_control.pipe(pid, 'status', timeout, sock_dir)
    except (OSError, TimeoutError):
        return None
    return dict(line.split(' ', 1) for line in reply.splitlines() if ' ' in line)


def unused(status):
    """Whether a status shows that nobody has used the window. An unknown one does not."""
    return (status is not None and status.get('test_run_used') == '0'
            and status.get('focused') == '0')


def problem(status, folder):
    """Why the player is not the test run that was asked for, or None when it is."""
    if status is None:
        return 'the player does not answer'
    if 'test_run' not in status:
        return 'the player is not in a test run'
    if os.path.normcase(status['test_run']) != os.path.normcase(folder):
        return 'the test run is in another folder: %s' % status['test_run']
    if status.get('test_run_audio') != 'silent':
        return 'the test run is not silent'
    return None


def window_use(status):
    """What a status says of the window's use, as information: never a reason to stop. A test
    run drops the user's keys and mouse, the window takes focus like any other, and the owner
    watches and drags it (lead, 2026-12-04)."""
    if status is not None and (status.get('test_run_used', '0') != '0'
                               or status.get('focused', '0') != '0'):
        return 'window used %s, focused %s (information only)' % (
            status.get('test_run_used'), status.get('focused'))
    return None


class Player:
    def __init__(self, process, sock_dir=None):
        self.process, self.pid, self.sock_dir = process, process.pid, sock_dir

    def running(self):
        return self.process.poll() is None

    def exits(self):
        """Whether the player ends by itself within QUIT_LIMIT. It sends nothing and ends
        nothing: a player that is quitting stops answering before it exits."""
        try:
            self.process.wait(QUIT_LIMIT)
        except subprocess.TimeoutExpired:
            return False
        return True

    def close(self):
        """Closes this script's own player, also when its window was used: a test run drops the
        user's keys and mouse, so nobody can be playing it."""
        if not self.running():
            return True
        status = fields(self.pid, sock_dir=self.sock_dir)
        if status is None and self.exits():
            print('player %d exited with code %s' % (self.pid, self.process.poll()), flush=True)
            return True
        try:
            play_control.pipe(self.pid, 'quit', 5.0, self.sock_dir)
        except (OSError, TimeoutError) as error:
            print('quit: %s' % error, flush=True)
        try:
            self.process.wait(QUIT_LIMIT)
        except subprocess.TimeoutExpired:
            # The process object's own handle, so it can only be this script's player. Its
            # job ends the game's process with it.
            print('player %d ignored quit: ending it' % self.pid, flush=True)
            self.process.terminate()
            self.process.wait(QUIT_LIMIT)
        return True


def check_start(player, folder, before, note=print, guard=None):
    """Waits for the player's first status: why it must not go on, or None. Window use and a
    change of the foreground window are only told to `note`."""
    deadline = time.monotonic() + START_LIMIT
    while player.running() and time.monotonic() < deadline:
        status = fields(player.pid, 1.0, play_host.socket_dir(folder))
        if guard:
            guard.status_fields(status or {}, guard.owner.now())
            guard.ensure()
        if status is not None:
            if foreground() != before:
                note('the foreground window changed while the player started '
                     '(information only)')
            if window_use(status):
                note(window_use(status))
            return problem(status, folder)
    if not player.running():
        return 'the player ended with exit code %s (see the output file)' % player.process.poll()
    return 'the player does not answer'


def drive(player, arguments, started):
    """Captures and sends commands until the limit: why it stopped early, or None."""
    due = sorted((float(at), line) for at, line in arguments.at)
    captures, next_capture = 0, arguments.every
    watch, next_look = getattr(arguments, 'watch', False), 0.0
    seen = {}  # Window use already told, so each change is told once.
    while (now := time.monotonic() - started) < arguments.seconds:
        if not player.running():
            return 'the player ended with exit code %s' % player.process.poll()
        if watch and now >= next_look:
            next_look = now + WATCH_EVERY
            try:
                found = quiet_gpu.look(player.pid)
            except (OSError, subprocess.SubprocessError) as error:
                found = ['GPU 1 cannot be read: %s' % error]
            if found:
                return 'GPU 1 is in use: %s' % '; '.join(found)
        if foreground()[1] == player.pid and not seen.get('front'):
            seen['front'] = True
            print("%6.1f the player's window is in front (information only)" % now, flush=True)
        status = fields(player.pid, sock_dir=player.sock_dir)
        if status is None and player.exits():
            return 'the player ended with exit code %s' % player.process.poll()
        if status is None:
            return 'the player does not answer'
        if window_use(status) and window_use(status) != seen.get('use'):
            seen['use'] = window_use(status)
            print('%6.1f %s' % (now, seen['use']), flush=True)
        while due and due[0][0] <= now:
            line = due.pop(0)[1]
            print('%6.1f %s: %s' % (now, line, send(player, line)), flush=True)
        if now >= next_capture:
            captures, next_capture = captures + 1, now + arguments.every
            line = 'capture %s' % os.path.join('captures', '%03d.png' % captures)
            print('%6.1f %s' % (now, send(player, line)), flush=True)
        time.sleep(0.25)
    return None


def send(player, line):
    try:
        return play_control.pipe(player.pid, line, 20.0, player.sock_dir).strip()
    except (OSError, TimeoutError) as error:
        return 'error: %s' % error


def play(arguments):
    arguments.folder = os.path.abspath(arguments.folder)
    output = Path('%s-%s.out.txt' % (arguments.folder, time.strftime('%Y%m%d-%H%M%S')))
    output.parent.mkdir(parents=True, exist_ok=True)
    before = foreground()
    with output.open('xb') as stream:
        process = subprocess.Popen(command(arguments), stdin=subprocess.DEVNULL, stdout=stream,
                                   stderr=subprocess.STDOUT, creationflags=FLAGS)
    player, started = Player(process, play_host.socket_dir(arguments.folder)), time.monotonic()
    print('player %d, output %s, limit %s s' % (player.pid, output, arguments.seconds), flush=True)
    error = None
    try:
        error = check_start(player, arguments.folder, before)
        if error is None:
            print('silent test run (window use is only logged)', flush=True)
            error = drive(player, arguments, started)
    finally:
        closed = player.close()
    if error:
        print('STOPPED: %s' % error, flush=True)
    return 0 if closed and not error else 1


def close(pid, sock_dir=None):
    """`sock_dir`: the run's socket folder on macOS (`--folder`), none on Windows."""
    status = fields(pid, sock_dir=sock_dir)
    if status is None or 'test_run' not in status:
        print('process %d is not a test run that answers: nothing was done' % pid)
        return 1
    print(play_control.pipe(pid, 'quit', 5.0, sock_dir).strip())
    return 0


def send_one(pid, line, sock_dir=None):
    """Sends one command to a running test run, such as a press after its last capture shows
    a menu. Only when its status says that it is a test run that nobody has used."""
    status = fields(pid, sock_dir=sock_dir)
    if status is None or 'test_run' not in status or not unused(status):
        print('process %d is not an unused test run that answers: nothing was sent' % pid)
        return 1
    print(send(argparse.Namespace(pid=pid, sock_dir=sock_dir), line))
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('exe', nargs='?')
    parser.add_argument('package', nargs='?')
    parser.add_argument('--folder')
    parser.add_argument('--seconds', type=float)
    parser.add_argument('--every', type=float, default=10.0)
    parser.add_argument('--at', nargs=2, action='append', default=[], metavar=('S', 'COMMAND'),
                        help=AT_HELP)
    parser.add_argument('--watch', action='store_true',
                        help='every 2 s, stop and close the run if anything that is not ours '
                             'uses GPU 1 (quiet_gpu.py)')
    parser.add_argument('--close', type=int, metavar='PID')
    parser.add_argument('--send', nargs=2, metavar=('PID', 'COMMAND'),
                        help='send one command to a running test run that nobody has used')
    arguments = parser.parse_args()
    # On macOS the player's socket is in its run folder: --close/--send find it by --folder.
    folder = os.path.abspath(arguments.folder) if arguments.folder else None
    sock_dir = play_host.socket_dir(folder) if folder else None
    if arguments.close is not None:
        return close(arguments.close, sock_dir)
    if arguments.send is not None:
        return send_one(int(arguments.send[0]), arguments.send[1], sock_dir)
    if not (arguments.exe and arguments.package and arguments.folder and arguments.seconds):
        parser.error('an exe, a package, --folder and --seconds are needed')
    return play(arguments)


if __name__ == '__main__':
    sys.exit(main())
