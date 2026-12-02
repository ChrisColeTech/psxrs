//! How much processor time this process and its child processes have used (kernel and user),
//! for the round-trip benchmark's idle case: the host and `lift-image.exe` together.

#[cfg(windows)]
mod windows {
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetProcessHandleCount, GetProcessTimes,
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    fn used(process: HANDLE) -> Duration {
        let zero = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let (mut made, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
        // SAFETY: four writable FILETIMEs; a failed call leaves them zero.
        unsafe { GetProcessTimes(process, &mut made, &mut ended, &mut kernel, &mut user) };
        let ticks =
            |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
    }

    /// This process's time and that of each running child.
    pub fn family_cpu() -> Duration {
        // SAFETY: the pseudo-handle is always live.
        let mut total = used(unsafe { GetCurrentProcess() });
        // SAFETY: plain calls; the snapshot is checked and closed.
        let (me, snapshot) = unsafe {
            (
                GetCurrentProcessId(),
                CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0),
            )
        };
        if snapshot == INVALID_HANDLE_VALUE {
            return total;
        }
        // SAFETY: plain data; its size is set before use.
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        // SAFETY: `snapshot` is live and `entry` is writable with its size set.
        let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
        while more {
            if entry.th32ParentProcessID == me {
                // SAFETY: plain call; a null handle is skipped.
                let child = unsafe {
                    OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID)
                };
                if !child.is_null() {
                    total += used(child);
                    // SAFETY: opened above, closed once.
                    unsafe { CloseHandle(child) };
                }
            }
            // SAFETY: as for `Process32FirstW`.
            more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
        }
        // SAFETY: closed once.
        unsafe { CloseHandle(snapshot) };
        total
    }

    /// Live handles and threads of this test process, for repeated lifecycle runs.
    pub fn resources() -> (u32, usize) {
        let mut handles = 0;
        // SAFETY: the pseudo-handle is live; output is writable.
        let got = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut handles) };
        assert_ne!(got, 0);
        // SAFETY: plain calls, snapshot checked and closed below.
        let (me, snapshot) = unsafe {
            (
                GetCurrentProcessId(),
                CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0),
            )
        };
        assert_ne!(snapshot, INVALID_HANDLE_VALUE);
        // SAFETY: plain data, with the required size initialized before the call.
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut threads = 0;
        // SAFETY: live snapshot and writable entry.
        let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while more {
            threads += usize::from(entry.th32OwnerProcessID == me);
            // SAFETY: same as Thread32First.
            more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        // SAFETY: snapshot is owned here and closed once.
        unsafe { CloseHandle(snapshot) };
        (handles, threads)
    }
}

#[cfg(windows)]
pub use windows::{family_cpu, resources};
