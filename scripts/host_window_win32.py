"""PID-scoped Win32 messages and window metadata for the opt-in host integration fixture."""
import ctypes as c
from ctypes import wintypes as w

WM_CLOSE, WM_KEYDOWN, WM_KEYUP = 0x10, 0x100, 0x101
WM_SYSKEYDOWN, WM_SYSKEYUP = 0x104, 0x105
WM_MOUSEWHEEL = 0x020a
REPEAT, ALT_CONTEXT, KEY_UP = 1 << 30, 1 << 29, 1 << 31
GW_OWNER = 4
MAIN_CLASS, HELP_CLASS, RESULT_CLASS = 'psxrs_window', 'PsxrsControls', 'PsxrsActionResult'
CALLBACK = c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
user = c.WinDLL('user32', use_last_error=True)


def bind(dll, name, result, *arguments):
    function = getattr(dll, name)
    function.restype, function.argtypes = result, list(arguments)
    return function


bind(user, 'EnumWindows', w.BOOL, CALLBACK, w.LPARAM)
bind(user, 'GetWindowThreadProcessId', w.DWORD, w.HWND, c.POINTER(w.DWORD))
bind(user, 'GetClassNameW', c.c_int, w.HWND, w.LPWSTR, c.c_int)
bind(user, 'GetWindowTextW', c.c_int, w.HWND, w.LPWSTR, c.c_int)
bind(user, 'IsWindowVisible', w.BOOL, w.HWND)
bind(user, 'IsWindowEnabled', w.BOOL, w.HWND)
bind(user, 'IsWindow', w.BOOL, w.HWND)
bind(user, 'GetWindow', w.HWND, w.HWND, w.UINT)
bind(user, 'GetWindowRect', w.BOOL, w.HWND, c.POINTER(w.RECT))
bind(user, 'GetDpiForWindow', w.UINT, w.HWND)
bind(user, 'PostMessageW', w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
bind(user, 'SetProcessDpiAwarenessContext', w.BOOL, c.c_void_p)
bind(user, 'GetForegroundWindow', w.HWND)


class GuiThread(c.Structure):
    _fields_ = [('size', w.DWORD), ('flags', w.DWORD), ('active', w.HWND), ('focus', w.HWND),
                ('capture', w.HWND), ('menu', w.HWND), ('move_size', w.HWND), ('caret', w.HWND),
                ('caret_rect', w.RECT)]


bind(user, 'GetGUIThreadInfo', w.BOOL, w.DWORD, c.POINTER(GuiThread))


def native_focus(hwnd, pid):
    owned(hwnd, pid)
    process = w.DWORD()
    thread = user.GetWindowThreadProcessId(hwnd, c.byref(process))
    info = GuiThread()
    info.size = c.sizeof(info)
    if not user.GetGUIThreadInfo(thread, c.byref(info)):
        raise c.WinError(c.get_last_error())
    return info.focus == hwnd and user.GetForegroundWindow() == hwnd


class Monitor(c.Structure):
    _fields_ = [('size', w.DWORD), ('monitor', w.RECT), ('work', w.RECT), ('flags', w.DWORD)]


class Scroll(c.Structure):
    _fields_ = [('size', w.UINT), ('mask', w.UINT), ('minimum', c.c_int),
                ('maximum', c.c_int), ('page', w.UINT), ('position', c.c_int), ('track', c.c_int)]


bind(user, 'MonitorFromWindow', w.HANDLE, w.HWND, w.DWORD)
bind(user, 'GetMonitorInfoW', w.BOOL, w.HANDLE, c.POINTER(Monitor))
bind(user, 'GetScrollInfo', w.BOOL, w.HWND, c.c_int, c.POINTER(Scroll))


def work_area(hwnd, pid):
    owned(hwnd, pid)
    info = Monitor()
    info.size = c.sizeof(info)
    if not user.GetMonitorInfoW(user.MonitorFromWindow(hwnd, 2), c.byref(info)):
        raise c.WinError(c.get_last_error())
    return [info.work.left, info.work.top, info.work.right, info.work.bottom]


def scroll(hwnd, pid):
    owned(hwnd, pid)
    info = Scroll()
    info.size, info.mask = c.sizeof(info), 0x17
    if not user.GetScrollInfo(hwnd, 1, c.byref(info)):
        raise c.WinError(c.get_last_error())
    return dict(position=info.position, maximum=max(0, info.maximum - info.page + 1),
                page=info.page, extent=info.maximum + 1)


def owned(hwnd, pid):
    found = w.DWORD()
    user.GetWindowThreadProcessId(hwnd, c.byref(found))
    if found.value != pid or not user.IsWindow(hwnd):
        raise RuntimeError('window is not owned by launched PID %d' % pid)


def text(hwnd, class_name=False):
    value = c.create_unicode_buffer(8192)
    (user.GetClassNameW if class_name else user.GetWindowTextW)(hwnd, value, len(value))
    return value.value


def windows(pid):
    found = {}
    @CALLBACK
    def visit(hwnd, _):
        process = w.DWORD()
        user.GetWindowThreadProcessId(hwnd, c.byref(process))
        if process.value == pid and user.IsWindowVisible(hwnd):
            found[text(hwnd, True)] = int(hwnd)
        return True
    if not user.EnumWindows(visit, 0):
        raise c.WinError(c.get_last_error())
    return found


def metadata(hwnd, pid):
    owned(hwnd, pid)
    rect = w.RECT()
    if not user.GetWindowRect(hwnd, c.byref(rect)):
        raise c.WinError(c.get_last_error())
    return dict(hwnd=hwnd, pid=pid, title=text(hwnd), window_class=text(hwnd, True),
                owner=user.GetWindow(hwnd, GW_OWNER), enabled=bool(user.IsWindowEnabled(hwnd)),
                rect=[rect.left, rect.top, rect.right, rect.bottom], dpi=user.GetDpiForWindow(hwnd),
                work_area=work_area(hwnd, pid), native_focus=native_focus(hwnd, pid))


def post(hwnd, pid, message, key=0, flags=0):
    owned(hwnd, pid)
    if not user.PostMessageW(hwnd, message, key, flags):
        raise c.WinError(c.get_last_error())


def key(hwnd, pid, code, repeats=0, system=False):
    down, up = (WM_SYSKEYDOWN, WM_SYSKEYUP) if system else (WM_KEYDOWN, WM_KEYUP)
    context = ALT_CONTEXT if system else 0
    post(hwnd, pid, down, code, 1 | context)
    for _ in range(repeats):
        post(hwnd, pid, down, code, 1 | context | REPEAT)
    post(hwnd, pid, up, code, 1 | context | REPEAT | KEY_UP)
