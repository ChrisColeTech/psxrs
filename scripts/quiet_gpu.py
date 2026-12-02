"""GPU 1 for a quiet test run: PCI bus 04. Busy means a process that nvidia-smi lists on bus 04
which is not the run's player or one of its children, and is a game, an emulator or a test
program. Builds and desktop apps never count. Everything here only reads; nothing is ended.
"""
import re
import subprocess

BUS = '00000000:04:00.0'
FLAGS = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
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


def parents(text):
    """`wmic process get ParentProcessId,ProcessId /format:csv` as pid: parent."""
    found = {}
    for line in text.splitlines():
        parts = [part.strip() for part in line.split(',')]
        if len(parts) == 3 and parts[1].isdigit() and parts[2].isdigit():
            found[int(parts[2])] = int(parts[1])
    return found


def descendants(root, family):
    found, grew = {root}, True
    while grew:
        grew = False
        for pid, parent in family.items():
            if parent in found and pid not in found:
                found.add(pid)
                grew = True
    return found


def busy(rows, ours):
    """A line for each process on bus 04 that is not ours and makes GPU 1 busy."""
    return ['%d %s' % (pid, path) for bus, pid, path in rows
            if bus == BUS and pid not in ours and GAME.search(path) and not BUILD.search(path)]


def look(player):
    """What makes GPU 1 busy beside `player` and its children, read now."""
    run = lambda command: subprocess.run(command, capture_output=True, text=True, timeout=20,
                                         creationflags=FLAGS, check=True).stdout
    rows = parse(run(['nvidia-smi', '--query-compute-apps=gpu_bus_id,pid,process_name',
                      '--format=csv,noheader']))
    family = parents(run(['wmic', 'process', 'get', 'ParentProcessId,ProcessId', '/format:csv']))
    return busy(rows, descendants(player, family))
