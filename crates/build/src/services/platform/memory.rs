//! Free memory for the compile scheduler: the smaller of the available physical memory and the
//! remaining commit, so neither RAM nor the page file (Windows) can be run out by admitted
//! compilers. On macOS the total comes from `sysctl(hw.memsize)` and the free pages from
//! `host_statistics64` (docs/13 §4.6).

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

/// Free physical memory for admitting compilers: the free and inactive page counts, never above
/// the total the hardware reports through `sysctl(hw.memsize)`.
#[cfg(not(windows))]
pub fn available_bytes() -> Result<u64, String> {
    let total = total_memory()?;
    let free = free_pages()?.saturating_mul(page_bytes()?);
    Ok(free.min(total))
}

/// The host's physical memory total, in bytes, via `sysctl(hw.memsize)`.
#[cfg(not(windows))]
fn total_memory() -> Result<u64, String> {
    let mut mib: [libc::c_int; 2] = [libc::CTL_HW, libc::HW_MEMSIZE];
    let mut total: u64 = 0;
    let mut length = std::mem::size_of::<u64>();
    // SAFETY: `mib` and `total` are writable for the call; a non-zero result is checked.
    let result = unsafe {
        libc::sysctl(
            mib.as_mut_ptr(),
            mib.len() as libc::c_uint,
            (&raw mut total).cast::<libc::c_void>(),
            &raw mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(total)
}

/// Free plus inactive pages from the host's virtual-memory statistics.
#[cfg(not(windows))]
fn free_pages() -> Result<u64, String> {
    // SAFETY: `statistics` is plain writable data; `count` starts at the array's length and the
    // call returns the filled count on success.
    let mut statistics: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: the host port is valid for the call; a non-zero result is a Mach error checked below.
    let result = unsafe {
        host_statistics64(
            mach_host_self(),
            libc::HOST_VM_INFO64,
            (&raw mut statistics).cast::<libc::integer_t>(),
            &raw mut count,
        )
    };
    if result != libc::KERN_SUCCESS {
        return Err(format!("host_statistics64: {result}"));
    }
    Ok(u64::from(statistics.free_count) + u64::from(statistics.inactive_count))
}

// `mach_host_self` and `host_statistics64`, declared here rather than through `libc`, whose
// `mach_host_self` binding is deprecated in favour of the `mach2` crate.
#[cfg(not(windows))]
unsafe extern "C" {
    fn mach_host_self() -> libc::mach_port_t;
    fn host_statistics64(
        host: libc::host_t,
        flavor: libc::host_flavor_t,
        info: *mut libc::integer_t,
        count: *mut libc::mach_msg_type_number_t,
    ) -> libc::kern_return_t;
}

/// The host page size in bytes.
#[cfg(not(windows))]
fn page_bytes() -> Result<u64, String> {
    // SAFETY: plain call; -1 is checked.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if page < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(page as u64)
}
