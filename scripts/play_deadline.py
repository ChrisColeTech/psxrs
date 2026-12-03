"""Bounded blocking operations and a player deadline independent of scenario progress."""
import ctypes
import os
import queue
import threading
import time

IO_GRACE = 1.0


def cancel_io(thread):
    """Cancel a synchronous Windows pipe read/write on this worker, never another process."""
    if os.name != 'nt' or thread.native_id is None:
        return
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.OpenThread.restype = ctypes.c_void_p
    kernel.OpenThread.argtypes = [ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
    kernel.CancelSynchronousIo.argtypes = [ctypes.c_void_p]
    kernel.CloseHandle.argtypes = [ctypes.c_void_p]
    handle = kernel.OpenThread(1, False, thread.native_id)
    if handle:
        try:
            kernel.CancelSynchronousIo(handle)
        finally:
            kernel.CloseHandle(handle)


def bounded(action, timeout, cancel=None):
    """One worker; cancellation and join are bounded even if the peer never answers."""
    answers = queue.Queue(maxsize=1)
    def work():
        try:
            answers.put((True, action()))
        except BaseException as error:
            answers.put((False, error))
    worker = threading.Thread(target=work, daemon=True)
    worker.start()
    worker.join(max(0, timeout))
    if worker.is_alive():
        failure = None
        try:
            if cancel:
                cancel()
        except Exception as error:
            failure = str(error)
        try:
            cancel_io(worker)
        finally:
            worker.join(IO_GRACE)
        raise TimeoutError('operation deadline exceeded; worker %s; cancellation error: %s' %
                           ('still blocked' if worker.is_alive() else 'cancelled', failure))
    good, value = answers.get_nowait()
    if not good:
        raise value
    return value


class Deadline:
    """Hard backstop: even a broken matcher/status consumer cannot keep the player alive.

    Normal code gets a small grace for releases/quit. The host owns its guest job, so ending
    this exact Popen handle ends that job as well. No PID discovery or owner-process queries.
    """
    def __init__(self, process, seconds, started=None, grace=2.0):
        self.process = process
        self.end = (time.monotonic() if started is None else started) + seconds
        self.forced = False
        self.timer = threading.Timer(max(0, self.end - time.monotonic()) + grace, self.expire)
        self.timer.daemon = True
        self.timer.start()

    def remaining(self):
        return max(0, self.end - time.monotonic())

    def expire(self):
        if self.process.poll() is None:
            self.forced = True
            self.process.kill()

    def close(self):
        self.timer.cancel()
        self.timer.join(IO_GRACE)
        if self.process.poll() is None:
            self.expire()
            self.process.wait(2)
