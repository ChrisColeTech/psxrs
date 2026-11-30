//! Free memory for the compile scheduler: the smaller of the available physical memory and the
//! remaining commit, so neither RAM nor the page file can be run out by admitted compilers.

#[cfg(windows)]
pub fn available_bytes() -> Result<u64, String> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    // SAFETY: `status` is a valid, writable MEMORYSTATUSEX with `dwLength` set as the API requires.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(status.ullAvailPhys.min(status.ullAvailPageFile))
}

#[cfg(not(windows))]
pub fn available_bytes() -> Result<u64, String> {
    Err("free-memory query is implemented for Windows only".to_owned())
}
