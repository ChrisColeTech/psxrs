"""Kill-on-close job scoped only to the subprocess launched by this fixture."""
import ctypes as c
from ctypes import wintypes as w

from host_window_win32 import bind

JOB_EXTENDED_LIMITS, KILL_ON_CLOSE = 9, 0x2000
kernel = c.WinDLL('kernel32', use_last_error=True)
bind(kernel, 'CreateJobObjectW', w.HANDLE, c.c_void_p, w.LPCWSTR)
bind(kernel, 'SetInformationJobObject', w.BOOL, w.HANDLE, c.c_int, c.c_void_p, w.DWORD)
bind(kernel, 'AssignProcessToJobObject', w.BOOL, w.HANDLE, w.HANDLE)
bind(kernel, 'CloseHandle', w.BOOL, w.HANDLE)


class Limits(c.Structure):
    _fields_ = [('process_time', c.c_int64), ('job_time', c.c_int64), ('flags', w.DWORD),
                ('min_working', c.c_size_t), ('max_working', c.c_size_t), ('active', w.DWORD),
                ('affinity', c.c_size_t), ('priority', w.DWORD), ('scheduling', w.DWORD)]


class Extended(c.Structure):
    _fields_ = [('basic', Limits), ('io', c.c_uint64 * 6),
                ('process_memory', c.c_size_t), ('job_memory', c.c_size_t),
                ('peak_process', c.c_size_t), ('peak_job', c.c_size_t)]


class Job:
    def __init__(self):
        self.handle = kernel.CreateJobObjectW(None, None)
        if not self.handle:
            raise c.WinError(c.get_last_error())
        limits = Extended()
        limits.basic.flags = KILL_ON_CLOSE
        if not kernel.SetInformationJobObject(self.handle, JOB_EXTENDED_LIMITS,
                                              c.byref(limits), c.sizeof(limits)):
            self.close()
            raise c.WinError(c.get_last_error())

    def attach(self, process):
        if not kernel.AssignProcessToJobObject(self.handle, int(process._handle)):
            process.kill()
            process.wait(5)
            raise c.WinError(c.get_last_error())

    def close(self):
        if self.handle:
            kernel.CloseHandle(self.handle)
            self.handle = None
