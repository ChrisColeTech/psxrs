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


def record_exit(result, process, deadline):
    """Record the final observation separately from any request to end the process."""
    try:
        result['exit_code'] = process.poll() if process else None
    except Exception as error:
        result['exit_code'] = None
        result['cleanup_errors'].append(f'final poll: {type(error).__name__}: {error}'[:300])
    if deadline:
        deadline.report(result)


class Deadline:
    """Hard backstop: even a broken matcher/status consumer cannot keep the player alive.

    Normal code gets a small grace for releases/quit. The host owns its guest job, so ending
    this exact Popen handle ends that job as well. No PID discovery or owner-process queries.
    """
    def __init__(self, process, seconds, started=None, grace=2.0):
        self.process = process
        self.started = time.monotonic() if started is None else started
        self.end = self.started + seconds
        self.timer_fired = None
        self.timer_poll = None
        self.lock = threading.Lock()
        self.attempts = []
        self.errors = []
        self.timer = threading.Timer(max(0, self.end - time.monotonic()) + grace, self.expire)
        self.timer.daemon = True
        self.timer.start()

    def remaining(self):
        return max(0, self.end - time.monotonic())

    def elapsed(self):
        return round(time.monotonic() - self.started, 6)

    @property
    def forced(self):
        return bool(self.attempts)

    def failure(self, operation, error):
        message = f'{operation}: {type(error).__name__}: {error}'
        with self.lock:
            self.errors.append(message[:300])

    def expire(self):
        with self.lock:
            self.timer_fired = self.elapsed()
        self.force('timer')

    def force(self, source):
        """Return whether exit still needs checking. A returned kill is not proof of death."""
        try:
            code = self.process.poll()
            observation = 'live' if code is None else f'exit {code}'
        except Exception as error:
            self.failure(source + ' poll', error)
            code, observation = None, 'error'
        # Claim before entering Popen. Never hold the lock across a process operation.
        # Retry an explicit error only, not a slow call or delayed exit notification.
        with self.lock:
            if source == 'timer':
                self.timer_poll = observation
            if code is not None:
                return False
            if self.attempts and self.attempts[-1]['state'] != 'error':
                return True
            attempt = dict(source=source, at_s=self.elapsed(), state='pending')
            self.attempts.append(attempt)
        try:
            self.process.kill()
        except Exception as error:
            self.failure(source + ' kill', error)
            state = 'error'
        else:
            state = 'returned'
        with self.lock:
            attempt.update(state=state, finished_s=self.elapsed())
        return True

    def close(self):
        try:
            self.timer.cancel()
        except Exception as error:
            self.failure('timer cancel', error)
        try:
            self.timer.join(IO_GRACE)
            if self.timer.is_alive():
                raise TimeoutError('timer still active after join')
        except Exception as error:
            self.failure('timer join', error)
        if self.force('close'):
            try:
                self.process.wait(2)
            except Exception as error:
                self.failure('close wait', error)

    def report(self, result):
        """Snapshot after the final exit poll, even if a callback outlasted its join."""
        with self.lock:
            attempts = [dict(item) for item in self.attempts]
            errors = list(self.errors)
            result['deadline'] = dict(timer_fired_s=self.timer_fired, timer_poll=self.timer_poll,
                                      attempts=attempts, errors=errors,
                                      exit_checked_s=self.elapsed())
        cleanup = result['cleanup_errors']
        code = result['exit_code']
        outcome = 'no exit observed' if code is None else f'observed exit code {code}'
        for attempt in attempts:
            cleanup.append('kill attempted (%s at +%.6fs, %s); %s' %
                           (attempt['source'], attempt['at_s'], attempt['state'], outcome))
        cleanup.extend('deadline: ' + error for error in errors)
