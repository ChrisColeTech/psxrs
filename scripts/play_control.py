"""Raw one-command psxrs control-pipe client, matching nxrs's exchange grammar."""
import time
import threading

from play_deadline import bounded


def pipe(pid, line, timeout=10.0):
    cancelled = threading.Event()
    return bounded(lambda: exchange(pid, line, timeout, cancelled), timeout, cancelled.set)


def exchange(pid, line, timeout, cancelled):
    name = r'\\.\pipe\psxrs_ctl_%d' % pid
    deadline = time.monotonic() + timeout
    while True:
        if cancelled.is_set():
            raise TimeoutError('control exchange cancelled')
        try:
            stream = open(name, 'r+b', buffering=0)
            break
        except OSError:
            if time.monotonic() >= deadline:
                raise TimeoutError('control pipe %d: no reply to %r' % (pid, line))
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
                data = stream.read(65536)
            except OSError as error:
                raise OSError('incomplete control reply for %r' % line) from error
            if not data:
                break
            reply += data
            if len(reply) > 1048576:
                raise OSError('control reply exceeds 1 MiB')
    return reply.decode('utf-8', 'replace')
