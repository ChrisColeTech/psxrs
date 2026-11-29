"""Raw one-command psxrs control-pipe client, matching nxrs's exchange grammar."""
import time


def pipe(pid, line, timeout=10.0):
    name = r'\\.\pipe\psxrs_ctl_%d' % pid
    deadline = time.monotonic() + timeout
    while True:
        try:
            stream = open(name, 'r+b', buffering=0)
            break
        except OSError:
            if time.monotonic() >= deadline:
                raise TimeoutError('control pipe %d: no reply to %r' % (pid, line))
            time.sleep(.1)
    with stream:
        stream.write((line + '\n').encode())
        reply = bytearray()
        while True:
            try:
                data = stream.read(65536)
            except OSError:
                break
            if not data:
                break
            reply += data
    return reply.decode('utf-8', 'replace')
