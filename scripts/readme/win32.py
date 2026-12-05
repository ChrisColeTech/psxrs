"""The few Windows calls the README GIF's recording needs: a process's main window, its client
area's screen origin, WM_CLOSE, child processes, and ending one process by its PID (never by
image name). Only record.py uses it."""
import ctypes
import time
from ctypes import wintypes

WM_CLOSE, PROCESS_TERMINATE, SYNCHRONIZE = 0x0010, 0x0001, 0x00100000
TH32CS_SNAPPROCESS, WAIT_TIMEOUT = 2, 0x102
# The launcher's own helpers: a started game is the child that is none of these.
NOT_GAMES = ('psxrs-build.exe', 'conhost.exe', 'cmd.exe', 'clang.exe', 'ld.lld.exe')


class ENTRY(ctypes.Structure):
    _fields_ = [('size', wintypes.DWORD), ('usage', wintypes.DWORD), ('pid', wintypes.DWORD),
                ('heap', ctypes.c_size_t), ('module', wintypes.DWORD),
                ('threads', wintypes.DWORD), ('parent', wintypes.DWORD),
                ('priority', ctypes.c_long), ('flags', wintypes.DWORD),
                ('exe', wintypes.WCHAR * 260)]


def _user():
    user = ctypes.WinDLL('user32')
    user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))  # per-monitor v2: pixels
    return user


def _kernel():
    kernel = ctypes.WinDLL('kernel32')
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel.OpenProcess.restype = wintypes.HANDLE
    return kernel


def windows_of(pid, title='psxrs'):
    """The visible top-level windows of a process: the one called `title` (the launcher's main
    window; its dialogs are windows too) first, then the largest client area first."""
    user, found = _user(), []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(hwnd, _):
        owner = wintypes.DWORD()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd):
            rect, text = wintypes.RECT(), ctypes.create_unicode_buffer(256)
            user.GetClientRect(hwnd, ctypes.byref(rect))
            user.GetWindowTextW(hwnd, text, 256)
            found.append((text.value == title, rect.right * rect.bottom, hwnd))
        return True

    user.EnumWindows(each, 0)
    return [hwnd for _, _, hwnd in sorted(found, reverse=True)]


def wait_window(pid, timeout):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        if found := windows_of(pid):
            return found[0]
        time.sleep(0.25)
    raise SystemExit('process %d showed no window within %d s' % (pid, timeout))


def client_origin(hwnd):
    point = wintypes.POINT(0, 0)
    _user().ClientToScreen(wintypes.HWND(hwnd), ctypes.byref(point))
    return point.x, point.y


def close_window(hwnd):
    _user().PostMessageW(wintypes.HWND(hwnd), WM_CLOSE, 0, 0)


def children(pid):
    """(pid, exe name) of each running child of pid."""
    kernel = _kernel()
    snap, entry, found = kernel.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0), ENTRY(), []
    entry.size = ctypes.sizeof(ENTRY)
    ok = kernel.Process32FirstW(snap, ctypes.byref(entry))
    while ok:
        if entry.parent == pid:
            found.append((entry.pid, entry.exe.lower()))
        ok = kernel.Process32NextW(snap, ctypes.byref(entry))
    kernel.CloseHandle(snap)
    return found


def wait_child(pid, before, timeout):
    """A new child of pid that is a game (not one of the launcher's helpers)."""
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        for child, exe in children(pid):
            if child not in before and exe not in NOT_GAMES:
                return child
        time.sleep(0.25)
    raise SystemExit('no game started by %d within %d s' % (pid, timeout))


def wait_gone(pid, timeout):
    kernel = _kernel()
    handle = kernel.OpenProcess(SYNCHRONIZE, False, pid)
    if not handle:
        return True
    try:
        return kernel.WaitForSingleObject(handle, int(timeout * 1000)) != WAIT_TIMEOUT
    finally:
        kernel.CloseHandle(handle)


def end_process(pid):
    kernel = _kernel()
    handle = kernel.OpenProcess(PROCESS_TERMINATE, False, pid)
    if handle:
        kernel.TerminateProcess(handle, 1)
        kernel.CloseHandle(handle)
