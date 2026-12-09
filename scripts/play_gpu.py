"""Granted runs use the PCI bus the grant names (`--bus`, bus 04 unless given); one game/test
workload on that card. The other card is another lane's and is not looked at.
Builds and desktop apps do not count. Availability never substitutes for the lead's grant.

On macOS there is one GPU (Apple silicon, the display's): there is no bus to name and no
`nvidia-smi` to read, so `use` names nothing, `start_check` has nothing to find busy and the
watcher is inert. The Mac's rule is the lead's sequencing of one window run at a time, which
the harness cannot read from the machine (docs/00 §4)."""
import ctypes
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from play_gpu_process import BUILD, GAME, LAUNCHER, ancestors, descendants, verdict

MAC = sys.platform == 'darwin'

BUS = '00000000:04:00.0'
LOG_BUS = 'PCI bus 04'
# The card that drives the monitor (AGENTS.md): every windowed game is listed on it.
DISPLAY_BUS = '00000000:02:00.0'
# The host's variable for its card (crates/gpu/src/constants.rs).
ENV = 'PSXRS_GPU_BUS'


def use(bus):
    """Makes `bus` (two hex digits, '02' or '04') the granted card; its name, as the game's
    environment takes it. Anything else is refused before a run starts. On macOS there is no
    bus: nothing is named and `--bus` means nothing."""
    global BUS, LOG_BUS
    if MAC:
        BUS, LOG_BUS = '', 'the Mac\'s one GPU'
        return ''
    text = str(bus).strip().lower()
    if len(text) != 2 or any(digit not in '0123456789abcdef' for digit in text):
        raise SystemExit('--bus %r is not a PCI bus: two hex digits, such as 02 or 04' % bus)
    BUS, LOG_BUS = '00000000:%s:00.0' % text.upper(), 'PCI bus %s' % text
    return '%s=%s' % (ENV, text)
LOOK_GAP = 0.0
LAND_LIMIT = 30.0
WATCH_EVERY = 1.0
FLAGS = getattr(subprocess, 'CREATE_NO_WINDOW', 0)


def parse(text):
    """nvidia-smi's compute-app lines as (bus, pid, path)."""
    rows = []
    for line in text.splitlines():
        parts = [part.strip() for part in line.split(',', 2)]
        if len(parts) == 3 and parts[1].isdigit():
            rows.append((parts[0].upper(), int(parts[1]), parts[2]))
    return rows


def listed():
    if MAC:
        return []
    text = subprocess.run(['nvidia-smi', '--query-compute-apps=gpu_bus_id,pid,process_name',
                           '--format=csv,noheader'], capture_output=True, text=True, timeout=10,
                          creationflags=FLAGS, check=True).stdout
    return parse(text)


def memory():
    """GPU 1's memory and use, for the progress lines."""
    if MAC:
        return 'one GPU (Apple silicon)'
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
    if MAC:
        return [], {}
    return listed(), family()


def busy(rows, processes, ours=()):
    """A line for each conflicting workload on the granted card, excluding our owned tree. A
    windowed game shows its frames on the monitor's card (DISPLAY_BUS) whatever card renders it,
    so nvidia-smi lists it there too: on that card, a process also listed on another card renders
    on the other one and is not counted (Windows reports no per-card memory to tell them apart)."""
    elsewhere = {pid for bus, pid, _ in rows if bus != DISPLAY_BUS}
    found = []
    for bus, pid, path in rows:
        if pid in ours or bus != BUS or (bus == DISPLAY_BUS and pid in elsewhere):
            continue
        why = verdict(pid, path, processes)
        if why:
            found.append('%d %s: %s' % (pid, path, why))
    return found


def start_check(say, looks=1, gap=LOOK_GAP, reader=look, sleep=time.sleep):
    """Immediate check of the granted card; availability does not confer a lead GPU grant."""
    if MAC:
        say('%s: one window run at a time is the lead\'s sequencing; nothing to read here' % LOG_BUS)
        return None
    for number in range(looks):
        if number:
            sleep(gap)
        try:
            rows, processes = reader()
        except (OSError, subprocess.SubprocessError) as error:
            return '%s cannot be read: %s' % (LOG_BUS, error)
        on = ['%s %d %s' % (bus, pid, path) for bus, pid, path in rows if bus == BUS]
        say('%s look %d: %s' % (LOG_BUS, number + 1, '; '.join(on) or 'nothing listed'))
        found = busy(rows, processes)
        if found:
            return '%s is in use: %s' % (LOG_BUS, '; '.join(found))
    return None


def landed(rows, processes, player, output):
    """(done, why not): whether our player is on the granted bus by its log's graphics line and by
    nvidia-smi. `done` is set when the answer can no longer change."""
    if MAC:
        lines = [line for line in output.splitlines() if line.startswith('graphics:')]
        if not lines:
            return False, 'the log has no graphics line'
        return True, None
    graphics = [line for line in output.splitlines() if line.startswith('graphics:')]
    if graphics and LOG_BUS not in graphics[0]:
        return True, 'the log says: %s' % graphics[0]
    ours = descendants(player, processes)
    buses = sorted({bus for bus, pid, _ in rows if pid in ours})
    # Shown on the monitor's card as well is not rendering there.
    if any(bus not in (BUS, DISPLAY_BUS) for bus in buses) or buses == [DISPLAY_BUS] != [BUS]:
        return True, 'nvidia-smi lists our player on %s' % ', '.join(buses)
    if not graphics:
        return False, 'the log has no graphics line'
    if not buses:
        return False, 'nvidia-smi does not list our player'
    return True, None


class Watcher(threading.Thread):
    """Looks at the granted bus every `every` seconds while a run goes on. The first time
    something that is not ours makes it busy, `on_busy` is called with why (it quits our player)
    and it stops."""

    def __init__(self, player, on_busy, reader=look, every=WATCH_EVERY):
        super().__init__(daemon=True)
        self.player, self.on_busy, self.reader, self.every = player, on_busy, reader, every
        self.stopped, self.found, self.errors = threading.Event(), None, 0

    def run(self):
        if MAC:
            return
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
        return 'GPU watcher did not stop within 10 seconds' if self.is_alive() else None
