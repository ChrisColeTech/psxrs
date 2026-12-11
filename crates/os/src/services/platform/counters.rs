//! The host's counters: the time-stamp counter and its rate, and the CPU time the process or
//! the calling thread has used. On x86-64 the counter is `rdtsc` and its rate comes from
//! CPUID.15H; on Apple silicon it is `mach_absolute_time` (timebase 125/3, a 24 MHz counter),
//! the same clock the lifted `rdtsc` and the build's thread sampler read (docs/13 §2.2 item 1).

use std::time::Duration;

use crate::RegistryError;

/// The Mach timebase for the arm64 `tsc_frequency` (deprecated in `libc`; the `mach2` crate owns
/// these symbols, so the two that are needed are named here).
#[cfg(not(target_arch = "x86_64"))]
#[repr(C)]
struct MachTimebaseInfo {
    numer: u32,
    denom: u32,
}

#[cfg(not(target_arch = "x86_64"))]
unsafe extern "C" {
    fn mach_absolute_time() -> u64;
    fn mach_timebase_info(info: *mut MachTimebaseInfo) -> i32;
}

/// The host's time-stamp counter.
#[cfg(target_arch = "x86_64")]
pub(crate) fn read_tsc() -> u64 {
    // SAFETY: RDTSC reads a counter; it has no memory operands and x86-64 always provides it.
    unsafe { std::arch::x86_64::_rdtsc() }
}

/// The host's time-stamp counter: on Apple silicon the Mach monotonic counter, whose rate
/// `tsc_frequency` reports.
#[cfg(not(target_arch = "x86_64"))]
pub(crate) fn read_tsc() -> u64 {
    // SAFETY: `mach_absolute_time` takes no arguments and returns the monotonic counter.
    unsafe { mach_absolute_time() }
}

#[cfg(target_arch = "x86_64")]
pub(crate) fn tsc_frequency() -> Result<u64, RegistryError> {
    let maximum = std::arch::x86_64::__cpuid(0).eax;
    if maximum < 0x15 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "CPUID.15H",
            "host does not enumerate TSC frequency",
        ));
    }
    let leaf = std::arch::x86_64::__cpuid(0x15);
    if leaf.eax == 0 || leaf.ebx == 0 || leaf.ecx == 0 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "CPUID.15H",
            "host returned an incomplete TSC ratio",
        ));
    }
    Ok(u64::from(leaf.ecx) * u64::from(leaf.ebx) / u64::from(leaf.eax))
}

/// The time-stamp counter's rate: on Apple silicon one tick is `numer`/`denom` nanoseconds, so
/// the rate is 10^9 · denom / numer (24 MHz on the 125/3 timebase). reference-matched: no
/// console crystal is available, so the host's own counter rate stands in.
#[cfg(not(target_arch = "x86_64"))]
pub(crate) fn tsc_frequency() -> Result<u64, RegistryError> {
    // SAFETY: `info` is writable for the two fields the call fills.
    let mut info = MachTimebaseInfo { numer: 0, denom: 0 };
    // SAFETY: plain call; a non-zero result (a Mach error) is checked.
    if unsafe { mach_timebase_info(&mut info) } != 0 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "mach_timebase_info",
            "the host timebase could not be read",
        ));
    }
    if info.numer == 0 || info.denom == 0 {
        return Err(RegistryError::new(
            "sceKernelGetTscFrequency",
            "mach_timebase_info",
            "the host timebase is zero",
        ));
    }
    Ok(1_000_000_000 * u64::from(info.denom) / u64::from(info.numer))
}

/// The user and system CPU time of the process, or of the calling thread when `thread`.
#[cfg(windows)]
pub(crate) fn cpu_times(thread: bool) -> Result<[Duration; 2], RegistryError> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes,
    };
    let mut times = [FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    }; 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: the pseudo handles need no closing; the four FILETIMEs are writable for the call.
    let done = unsafe {
        if thread {
            GetThreadTimes(GetCurrentThread(), created, exited, kernel, user)
        } else {
            GetProcessTimes(GetCurrentProcess(), created, exited, kernel, user)
        }
    };
    if done == 0 {
        let error = std::io::Error::last_os_error().to_string();
        return Err(RegistryError::new("getrusage", "host CPU times", error));
    }
    // FILETIME counts 100-nanosecond intervals.
    let span = |time: &FILETIME| {
        let ticks = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        Duration::from_nanos(ticks.saturating_mul(100))
    };
    Ok([span(&times[3]), span(&times[2])])
}

/// The user and system CPU time. macOS has no `RUSAGE_THREAD` (docs/13 §0.2): the thread arm reads
/// the calling thread's combined CPU time from `CLOCK_THREAD_CPUTIME_ID`, which cannot split user
/// from system, so the whole amount is reported as user time and system stays zero.
#[cfg(not(windows))]
pub(crate) fn cpu_times(thread: bool) -> Result<[Duration; 2], RegistryError> {
    if thread {
        // SAFETY: `total` is plain data; zero is a valid value before the call fills it.
        let mut total: libc::timespec = unsafe { std::mem::zeroed() };
        // SAFETY: plain call; a non-zero result is checked.
        if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut total) } != 0 {
            return Err(host_time_error());
        }
        return Ok([timespec_span(&total), Duration::ZERO]);
    }
    // SAFETY: `usage` is plain data; zero is a valid value before the call fills it.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: plain call; a non-zero result is checked.
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) } != 0 {
        return Err(host_time_error());
    }
    Ok([timeval_span(&usage.ru_utime), timeval_span(&usage.ru_stime)])
}

#[cfg(not(windows))]
fn host_time_error() -> RegistryError {
    RegistryError::new(
        "getrusage",
        "host CPU times",
        std::io::Error::last_os_error().to_string(),
    )
}

#[cfg(not(windows))]
fn timeval_span(time: &libc::timeval) -> Duration {
    Duration::new(time.tv_sec as u64, time.tv_usec as u32 * 1_000)
}

#[cfg(not(windows))]
fn timespec_span(time: &libc::timespec) -> Duration {
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}
