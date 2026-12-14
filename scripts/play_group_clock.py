"""Opt-in Windows lift clock evidence. Never supplies a timeout or schedules a command."""
import ctypes
import math
import sys
import time

NS = 1_000_000_000


def units(info, hz):
    if (info.implementation != 'QueryPerformanceCounter()' or not info.monotonic
            or info.adjustable or hz <= 0 or not math.isclose(info.resolution, 1 / hz)):
        raise ValueError('perf_counter does not match Windows QPC')


def checked(sample, hz):
    """Check the actual origin and units, not just the implementation name."""
    keys = ('ticks_before', 'perf_ns', 'ticks_after', 'hz')
    if not isinstance(sample, dict) or any(type(sample.get(k)) is not int for k in keys):
        raise ValueError('missing QPC sample')
    a, n, b, frequency = (sample[k] for k in keys)
    if hz <= 0 or frequency != hz or not 0 <= a <= b:
        raise ValueError('invalid QPC frequency or order')
    # Raw tick conversions can straddle a fractional ns. Do not use floating point.
    if not a * NS // hz <= n <= -(-b * NS // hz):
        raise ValueError('perf_counter_ns outside raw QPC bracket')
    return n


class Clock:
    """On failure keep controlling normally and make the evidence unusable."""
    def __init__(self):
        self.error = None
        try:
            if sys.platform != 'win32':
                raise ValueError('Windows QPC unavailable')
            kernel = ctypes.WinDLL('kernel32')
            self.counter = kernel.QueryPerformanceCounter
            self.hz = self.read(kernel.QueryPerformanceFrequency)
            units(time.get_clock_info('perf_counter'), self.hz)
        except (AttributeError, OSError, ValueError) as error:
            self.error = str(error)

    @staticmethod
    def read(query):
        value = ctypes.c_longlong()
        if not query(ctypes.byref(value)):
            raise OSError('Windows performance counter unavailable')
        return value.value

    def sample(self):
        if self.error is None:
            try:
                a = self.read(self.counter)
                n = time.perf_counter_ns()
                b = self.read(self.counter)
                sample = dict(hz=self.hz, perf_ns=n, ticks_before=a, ticks_after=b)
                checked(sample, self.hz)
                return sample
            except (AttributeError, OSError, ValueError, OverflowError) as error:
                self.error = str(error)
        return dict(error=self.error)
