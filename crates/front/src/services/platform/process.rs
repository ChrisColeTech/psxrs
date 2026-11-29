use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

pub fn cpu_seconds() -> f64 {
    // SAFETY: pseudo-handle is always valid and every FILETIME output points to initialized storage.
    unsafe {
        let (mut created, mut exited, mut kernel, mut user) = std::mem::zeroed();
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        );
        filetime(kernel) + filetime(user)
    }
}

pub fn private_mb() -> f64 {
    // SAFETY: the structure carries its documented byte size and the pseudo-handle is always valid.
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            counters.cb,
        );
        counters.PrivateUsage as f64 / 1_048_576.0
    }
}

fn filetime(value: FILETIME) -> f64 {
    ((u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime)) as f64 / 1e7
}
