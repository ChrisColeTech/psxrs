"""Owned help geometry/scroll assertions for the next explicitly granted window run."""
from host_window_win32 import HELP_CLASS, WM_MOUSEWHEEL, metadata, post, scroll

HOME, END, PAGE_UP, PAGE_DOWN, UP, DOWN = 0x24, 0x23, 0x21, 0x22, 0x26, 0x28
WHEEL_DELTA = 120


def contained(rect, work):
    left, top, right, bottom = rect
    return work[0] <= left < right <= work[2] and work[1] <= top < bottom <= work[3]


def check(run, hwnd, name):
    info = metadata(hwnd, run.process.pid)
    assert contained(info['rect'], info['work_area']), info
    run.mark('help-workarea-contained', **info)
    state = lambda: scroll(hwnd, run.process.pid)
    original = state()
    run.snap(name, HELP_CLASS)
    if original['maximum'] == 0:
        run.mark('help-content-fits', scroll=original)
        return
    run.key(hwnd, END)
    run.wait(lambda: state()['position'] == state()['maximum'], 'End reaches final help line')
    run.snap(name + '-bottom', HELP_CLASS)
    run.key(hwnd, HOME)
    run.wait(lambda: state()['position'] == 0, 'Home restores first help line')
    run.key(hwnd, PAGE_DOWN)
    run.wait(lambda: state()['position'] > 0, 'PageDown scrolls help')
    run.key(hwnd, PAGE_UP)
    run.wait(lambda: state()['position'] == 0, 'PageUp restores help')
    run.key(hwnd, DOWN)
    run.wait(lambda: state()['position'] > 0, 'Down scrolls help')
    run.key(hwnd, UP)
    run.wait(lambda: state()['position'] == 0, 'Up restores help')
    post(hwnd, run.process.pid, WM_MOUSEWHEEL, ((-WHEEL_DELTA) & 0xffff) << 16)
    run.wait(lambda: state()['position'] > 0, 'wheel scrolls help')
    post(hwnd, run.process.pid, WM_MOUSEWHEEL, WHEEL_DELTA << 16)
    run.wait(lambda: state()['position'] == 0, 'wheel restores help')
    run.mark('help-scroll-navigation', before=original, after=state())
