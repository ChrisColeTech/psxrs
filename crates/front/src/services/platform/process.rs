use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Console::GetConsoleCP;
use windows_sys::Win32::System::Diagnostics::Debug::{
    GetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX,
    SetErrorMode,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

/// Keeps this process and the ones it starts (they inherit it) from showing Windows' error
/// dialogs. Refuses when there is no console for the game's process to share: Windows would
/// open one in a window, which takes the focus.
pub fn prepare_test_run() -> Result<(), String> {
    // SAFETY: a plain query; 0 means that this process has no console.
    if unsafe { GetConsoleCP() } == 0 {
        let words = crate::constants::test_run::NO_CONSOLE;
        return Err(format!("{}: {words}", crate::constants::test_run::REFUSED));
    }
    let quiet = SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX;
    // SAFETY: it only adds to the process's own error mode.
    unsafe { SetErrorMode(GetErrorMode() | quiet) };
    Ok(())
}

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
