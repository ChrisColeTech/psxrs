"""GPU 1 for test runs: PCI bus 04, whatever index Vulkan or nvidia-smi gives it (BATTLE2.md, run
48). Busy means a process that nvidia-smi lists on bus 04 which is not ours and is a game, an
emulator, a test program (from D:\\Projects or a target folder), or a child of the owner's nxrs
launcher. Builds and desktop apps never count, nor the launcher left open with no child but builds.
Everything here only reads; nothing is ended.
"""
import ctypes
import re
import subprocess
import threading
import time
from ctypes import wintypes

BUS = '00000000:04:00.0'
LOG_BUS = 'PCI bus 04'
LOOK_GAP = 30.0
LAND_LIMIT = 30.0
WATCH_EVERY = 1.0
FLAGS = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
LAUNCHER = re.compile(r'\\dist\\nxrs\\nxrs\.exe$', re.I)
BUILD = re.compile(r'(^|\\)(cargo|rustc|rustdoc|clippy-driver|link|lld-link|clang[\w+-]*|cl|'
                   r'nxrs-build[\w-]*)\.exe$', re.I)
GAME = re.compile(r'shadps4|ryujinx|yuzu|suyu|\\eden|rpcs3|pcsx|\\games\\|steamapps|'
                  r'^[a-z]:\\projects\\|\\target\\|lift-image|psxrs|nxrs', re.I)


def parse(text):
    """nvidia-smi's compute-app lines as (bus, pid, path)."""
    rows = []
    for line in text.splitlines():
        parts = [part.strip() for part in line.split(',', 2)]
        if len(parts) == 3 and parts[1].isdigit():
            rows.append((parts[0].upper(), int(parts[1]), parts[2]))
    return rows


def listed():
    text = subprocess.run(['nvidia-smi', '--query-compute-apps=gpu_bus_id,pid,process_name',
                           '--format=csv,noheader'], capture_output=True, text=True, timeout=10,
                          creationflags=FLAGS, check=True).stdout
    return parse(text)


def memory():
    """GPU 1's memory and use, for the progress lines."""
    try:
        return subprocess.run(['nvidia-smi', '-i', BUS, '--query-gpu=memory.used,utilization.gpu',
                               '--format=csv,noheader'], capture_output=True, text=True,
                              timeout=10, creationflags=FLAGS).stdout.strip()
    except (OSError, subprocess.SubprocessError) as error:
        return 'unknown (%s)' % error


class Entry(ctypes.Structure):
    _fields_ = [('size', wintypes.DWORD), ('usage', wintypes.DWORD), ('pid', wintypes.DWORD),
                ('heap', ctypes.c_size_t), ('module', wintypes.DWORD),
                ('threads', wintypes.DWORD), ('parent', wintypes.DWORD),
                ('priority', ctypes.c_long), ('flags', wintypes.DWORD),
                ('name', ctypes.c_wchar * 260)]


def image(kernel, pid):
    handle = kernel.OpenProcess(0x1000, False, pid)
    if not handle:
        return ''
    size, text = wintypes.DWORD(1024), ctypes.create_unicode_buffer(1024)
    found = kernel.QueryFullProcessImageNameW(handle, 0, text, ctypes.byref(size))
    kernel.CloseHandle(handle)
    return text.value if found else ''


def family():
    """Every process as pid: (parent, full path, or the name when the path cannot be read)."""
    kernel = ctypes.WinDLL('kernel32')
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    kernel.QueryFullProcessImageNameW.argtypes = [wintypes.HANDLE, wintypes.DWORD,
                                                  wintypes.LPWSTR, ctypes.POINTER(wintypes.DWORD)]
    snapshot, entry, found = kernel.CreateToolhelp32Snapshot(2, 0), Entry(), {}
    entry.size = ctypes.sizeof(Entry)
    more = kernel.Process32FirstW(snapshot, ctypes.byref(entry))
    while more:
        found[entry.pid] = (entry.parent, image(kernel, entry.pid) or entry.name)
        more = kernel.Process32NextW(snapshot, ctypes.byref(entry))
    kernel.CloseHandle(snapshot)
    return found


def look():
    return listed(), family()


def descendants(root, processes):
    found, grew = {root}, True
    while grew:
        grew = False
        for pid, (parent, _) in processes.items():
            if parent in found and pid not in found and pid != parent:
                found.add(pid)
                grew = True
    return found


def ancestors(pid, processes):
    chain = []
    while pid in processes and len(chain) < 32:
        pid = processes[pid][0]
        if not pid or pid in chain:
            break
        chain.append(pid)
    return chain


def verdict(pid, path, processes):
    """Why this process on bus 04 makes GPU 1 busy, or None when it does not."""
    path = path if path and '\\' in path else processes.get(pid, (0, path))[1]
    if BUILD.search(path or ''):
        return None
    if LAUNCHER.search(path or ''):
        children = sorted(child for child in descendants(pid, processes) - {pid}
                          if not BUILD.search(processes[child][1]))
        return 'the nxrs launcher, with child processes %s' % children if children else None
    for parent in ancestors(pid, processes):
        if LAUNCHER.search(processes.get(parent, (0, ''))[1]):
            return 'a child of the nxrs launcher (%d)' % parent
    if not path or '\\' not in path:
        return 'a program whose path cannot be read'
    return 'a game, emulator or test' if GAME.search(path) else None


def busy(rows, processes, ours=()):
    """A line for each process on bus 04 that is not ours and makes GPU 1 busy."""
    found = []
    for bus, pid, path in rows:
        if bus != BUS or pid in ours:
            continue
        why = verdict(pid, path, processes)
        if why:
            found.append('%d %s: %s' % (pid, path, why))
    return found


def start_check(say, looks=2, gap=LOOK_GAP, reader=look, sleep=time.sleep):
    """Two looks, `gap` seconds apart: why the start must be refused, or None."""
    for number in range(looks):
        if number:
            sleep(gap)
        try:
            rows, processes = reader()
        except (OSError, subprocess.SubprocessError) as error:
            return 'GPU 1 cannot be read: %s' % error
        on = ['%d %s' % (pid, path) for bus, pid, path in rows if bus == BUS]
        say('GPU 1 look %d: %s' % (number + 1, '; '.join(on) or 'nothing listed'))
        found = busy(rows, processes)
        if found:
            return 'GPU 1 is in use: %s' % '; '.join(found)
    return None


def landed(rows, processes, player, output):
    """(done, why not): whether our player is on bus 04 by its log's graphics line and by
    nvidia-smi. `done` is set when the answer can no longer change."""
    graphics = [line for line in output.splitlines() if line.startswith('graphics:')]
    if graphics and LOG_BUS not in graphics[0]:
        return True, 'the log says: %s' % graphics[0]
    ours = descendants(player, processes)
    buses = sorted({bus for bus, pid, _ in rows if pid in ours})
    if any(bus != BUS for bus in buses):
        return True, 'nvidia-smi lists our player on %s' % ', '.join(buses)
    if not graphics:
        return False, 'the log has no graphics line'
    if not buses:
        return False, 'nvidia-smi does not list our player'
    return True, None


class Watcher(threading.Thread):
    """Looks at bus 04 every `every` seconds while a run goes on. The first time something that
    is not ours makes it busy, `on_busy` is called with why (it quits our player) and it stops."""

    def __init__(self, player, on_busy, reader=look, every=WATCH_EVERY):
        super().__init__(daemon=True)
        self.player, self.on_busy, self.reader, self.every = player, on_busy, reader, every
        self.stopped, self.found, self.errors = threading.Event(), None, 0

    def run(self):
        while not self.stopped.wait(self.every):
            try:
                rows, processes = self.reader()
            except (OSError, subprocess.SubprocessError):
                self.errors += 1
                continue
            found = busy(rows, processes, descendants(self.player, processes))
            if found:
                self.found = '; '.join(found)
                self.on_busy(self.found)
                return

    def stop(self):
        self.stopped.set()
        self.join(10)
