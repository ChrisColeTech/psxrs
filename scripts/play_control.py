"""Raw one-command psxrs control-pipe client, matching nxrs's exchange grammar."""
import time
import threading
import os

from play_deadline import bounded

DISCONNECT_ERRORS = (109, 233)
READ_SIZE = 65536
MAX_REPLY = 1048576


def read_chunk(stream, size):
    """Keep native WinError codes: CRT FileIO.read maps ERROR_PIPE_NOT_CONNECTED to EINVAL."""
    if os.name != 'nt':
        return stream.read(size)
    import _winapi
    import ctypes
    import msvcrt
    data, error = _winapi.ReadFile(msvcrt.get_osfhandle(stream.fileno()), size)
    if error:
        raise ctypes.WinError(error)
    return data


def reply_failure(pid, line, reason, error=None):
    detail = 'incomplete control reply for %r from pipe %d: %s' % (line, pid, reason)
    if error is not None:
        detail += '; original error: %s' % error
    failure = OSError(getattr(error, 'errno', None), detail)
    if getattr(error, 'winerror', None) is not None:
        failure.winerror = error.winerror
    raise failure from error


def complete_reply(reply, pid, line, error=None):
    """Validate only at EOF/disconnect; a newline alone never ends a multi-line reply."""
    if not reply.strip() or not reply.endswith(b'\n'):
        reply_failure(pid, line, 'empty or truncated reply (%d bytes)' % len(reply), error)
    try:
        return reply.decode('utf-8')
    except UnicodeDecodeError as invalid:
        reply_failure(pid, line, 'invalid UTF-8: %s' % invalid,
                      error if error is not None else invalid)


def pipe(pid, line, timeout=10.0, sock_dir=None):
    cancelled = threading.Event()
    try:
        return bounded(lambda: exchange(pid, line, timeout, cancelled, sock_dir), timeout, cancelled.set)
    except TimeoutError as error:
        if error.errno is not None or getattr(error, 'winerror', None) is not None:
            raise  # A native transport timeout already carries its code/cause/command context.
        raise TimeoutError('control pipe %d for %r: %s' % (pid, line, error)) from error


def _socket_path(pid, sock_dir):
    """The Unix socket path: `<run dir>/psxrs_ctl_<pid>.sock`, falling back to the short fixed
    folder the server uses for an over-long `sun_path` (its run log names which one, docs/13 4.4)."""
    name = 'psxrs_ctl_%d.sock' % pid
    if sock_dir:
        candidate = os.path.join(sock_dir, name)
        if len(candidate.encode('utf-8')) + 1 <= 104:
            return candidate
    return os.path.join('/tmp', 'psxrs', name)


def _connect(pid, sock_dir, timeout):
    """Opens the control endpoint: the Windows named pipe, or a Unix socket on the Mac."""
    if os.name == 'nt':
        return open(r'\\.\pipe\psxrs_ctl_%d' % pid, 'r+b', buffering=0)
    socket = _socket_socket()
    path = _socket_path(pid, sock_dir)
    try:
        socket.settimeout(timeout)
        socket.connect(path)
        return socket.makefile('rwb', buffering=0)
    except BaseException:
        socket.close()
        raise


def _socket_socket():
    import socket
    return socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)


def exchange(pid, line, timeout, cancelled, sock_dir=None):
    deadline = time.monotonic() + timeout
    while True:
        if cancelled.is_set():
            raise TimeoutError('control exchange cancelled')
        try:
            stream = _connect(pid, sock_dir, timeout)
            break
        except OSError as error:
            if time.monotonic() >= deadline:
                raise TimeoutError('control %d: no reply to %r' % (pid, line)) from error
            time.sleep(.1)
    with stream:
        if cancelled.is_set():
            raise TimeoutError('control exchange cancelled before write')
        stream.write((line + '\n').encode())
        reply = bytearray()
        while True:
            if cancelled.is_set():
                raise TimeoutError('control exchange cancelled during read')
            try:
                data = read_chunk(stream, READ_SIZE)
            except OSError as error:
                if cancelled.is_set():
                    raise TimeoutError('control exchange cancelled during read') from error
                if getattr(error, 'winerror', None) in DISCONNECT_ERRORS:
                    return complete_reply(reply, pid, line, error)
                reply_failure(pid, line, 'unexpected read error', error)
            if cancelled.is_set():
                raise TimeoutError('control exchange cancelled during read')
            if not data:
                return complete_reply(reply, pid, line)
            reply += data
            if len(reply) > MAX_REPLY:
                reply_failure(pid, line, 'control reply exceeds 1 MiB')
