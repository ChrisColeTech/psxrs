//! The host's counters: the time-stamp counter and its rate, and the CPU time the process or
//! the calling thread has used.

use std::time::Duration;

use crate::RegistryError;

/// The host's time-stamp counter.
pub(crate) fn read_tsc() -> u64 {
    // SAFETY: RDTSC reads a counter; it has no memory operands and x86-64 always provides it.
    unsafe { std::arch::x86_64::_rdtsc() }
}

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

#[cfg(not(windows))]
pub(crate) fn cpu_times(_thread: bool) -> Result<[Duration; 2], RegistryError> {
    let reason = "only the Windows CPU time reader exists";
    Err(RegistryError::new("getrusage", "host CPU times", reason))
}
