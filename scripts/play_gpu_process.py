"""Pure workload classification over existing PID/parent/image snapshots."""
import re

LAUNCHER = re.compile(r'\\dist\\nxrs\\nxrs\.exe$', re.I)
# Existing filename-only heuristic: nxrs-build play hosts cannot be distinguished here.
BUILD = re.compile(r'(^|\\)(cargo|rustc|rustdoc|clippy-driver|link|lld-link|clang[\w+-]*|cl|'
                   r'nxrs-build[\w-]*)\.exe$', re.I)
GAME = re.compile(r'shadps4|ryujinx|yuzu|suyu|\\eden|rpcs3|pcsx|\\games\\|steamapps|'
                  r'^[a-z]:\\projects\\|\\target\\|lift-image|psxrs|nxrs', re.I)
CONSOLE = re.compile(r'(^|\\)conhost\.exe$', re.I)
SYSTEM_CONSOLE = re.compile(r'[a-z]:\\windows\\system32\\conhost\.exe', re.I)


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


def build_support(pid, path, processes):
    if BUILD.search(path or ''):
        return True
    if not SYSTEM_CONSOLE.fullmatch(path or ''):
        return False
    builder_seen = False
    for parent in ancestors(pid, processes):
        image = processes.get(parent, (0, ''))[1]
        if LAUNCHER.search(image or ''):
            return builder_seen
        if not BUILD.search(image or ''):
            return False  # A game/unknown intermediary is not compiler ancestry.
        builder_seen = True
    return False  # Missing, truncated or cyclic ancestry does not establish launcher ownership.


def verdict(pid, path, processes):
    """A conflict reason, or None for recognized build/support/desktop activity."""
    path = path if path and '\\' in path else processes.get(pid, (0, path))[1]
    if build_support(pid, path, processes):
        return None
    if LAUNCHER.search(path or ''):
        children = sorted(child for child in descendants(pid, processes) - {pid}
                          if not build_support(child, processes[child][1], processes))
        return 'the nxrs launcher, with child processes %s' % children if children else None
    for parent in ancestors(pid, processes):
        if LAUNCHER.search(processes.get(parent, (0, ''))[1]):
            return 'a child of the nxrs launcher (%d)' % parent
    if CONSOLE.search(path or ''):
        return 'a console host without recognized launcher build ancestry'
    if not path or '\\' not in path:
        return 'a program whose path cannot be read'
    return 'a game, emulator or test' if GAME.search(path) else None
