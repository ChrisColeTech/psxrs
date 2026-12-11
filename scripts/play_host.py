"""What this machine is, for the harness: the host program and lift image names, the capture
verb and the folders a run's pictures and socket go in. Windows keeps its `.exe`, its named pipe
and its game-frame `capture`; macOS uses `psxrs-build`, `lift-image.dylib`, the in-process
window picture (`capture`/`shot` both read the presenter's retained frame) and the Unix socket
at the run folder (docs/13 §4.4, §4.9)."""
import os
import sys

MAC = sys.platform == 'darwin'


def program(name):
    """The host program's file name (`psxrs-build.exe` / `psxrs-build`)."""
    return name + ('' if MAC else '.exe')


def image(name):
    """The lift image's file name (`lift-image.exe` / `lift-image.dylib`)."""
    return name + ('.dylib' if MAC else '.exe')


def path(*parts):
    """A path in a control command or a capture request: the host's own separator."""
    return os.path.join(*parts)


def socket_dir(run_dir):
    """Where the control endpoint is: the run folder's socket on macOS, none (a named pipe)
    on Windows. `play_control.pipe` takes it so an over-long path can fall back as the server
    does."""
    return run_dir if MAC else None