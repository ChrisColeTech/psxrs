//! Reading and writing the lifted guest's memory straight in its process. The runner tells
//! `lift-run` the host address of guest address 0 (`BASE`); a guest range is then one
//! `ReadProcessMemory` or `NtWriteVirtualMemory` call instead of hex text over the pipe, which
//! makes surfaces, command buffers and import arguments affordable. The kernel checks the
//! range, so memory that is not committed, or does not allow the access, is an error here and a
//! fault in neither process.

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{
        CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    #[link(name = "ntdll")]
    unsafe extern "system" {
        /// The system call under `WriteProcessMemory`, which first asks for the whole region's
        /// protection: that takes longer the larger the region is (40 ms for one of a title's,
        /// of 2 GB), and it makes read-only code writable. This call does neither.
        fn NtWriteVirtualMemory(
            process: HANDLE,
            address: *const c_void,
            bytes: *const c_void,
            count: usize,
            done: *mut usize,
        ) -> i32;
        /// `GetWriteWatch` for another process: the written pages of a range of a reservation
        /// made with `MEM_WRITE_WATCH`, and with flag 1 their flags cleared in the same call.
        fn NtGetWriteWatch(
            process: HANDLE,
            flags: u32,
            address: *const c_void,
            size: usize,
            pages: *mut *mut c_void,
            count: *mut usize,
            granularity: *mut u32,
        ) -> i32;
    }

    /// Clears the written flags in `NtGetWriteWatch`.
    const RESET: u32 = 1;

    /// A handle of our own to the guest process, kept after the `Child` is gone.
    pub struct ProcessMemory(HANDLE);

    // SAFETY: a process handle is a kernel object reference usable from any thread.
    unsafe impl Send for ProcessMemory {}
    // SAFETY: both calls on one handle may be made concurrently.
    unsafe impl Sync for ProcessMemory {}

    impl ProcessMemory {
        pub fn open(child: &Child) -> Result<Self, String> {
            Self::duplicate(child.as_raw_handle())
        }

        /// This process, for tests that watch their own memory.
        #[cfg(test)]
        pub(crate) fn this_process() -> Result<Self, String> {
            // SAFETY: the pseudo-handle is always live.
            Self::duplicate(unsafe { GetCurrentProcess() })
        }

        pub(super) fn duplicate(source: HANDLE) -> Result<Self, String> {
            let mut handle: HANDLE = std::ptr::null_mut();
            // SAFETY: `source` is live for this call and `handle` receives the copy.
            let ok = unsafe {
                let me = GetCurrentProcess();
                DuplicateHandle(me, source, me, &mut handle, 0, 0, DUPLICATE_SAME_ACCESS)
            };
            if ok == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(Self(handle))
        }

        /// Fills `bytes` from the process's memory at `address`.
        pub fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), String> {
            let mut done = 0usize;
            // SAFETY: `bytes` is writable for its length; the kernel validates the remote range
            // and fails the call for memory that is not committed.
            let ok = unsafe {
                ReadProcessMemory(
                    self.0,
                    address as usize as *const _,
                    bytes.as_mut_ptr().cast(),
                    bytes.len(),
                    &mut done,
                )
            };
            if ok == 0 || done != bytes.len() {
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(())
        }

        /// Writes `bytes` to the process's memory at `address`. After an error, the part of the
        /// range before the memory that refused may have been written.
        pub fn write(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
            let mut done = 0usize;
            // SAFETY: `bytes` is readable for its length; the kernel validates the remote range
            // and fails the call for memory that is not committed or not writable.
            let status = unsafe {
                NtWriteVirtualMemory(
                    self.0,
                    address as usize as *const _,
                    bytes.as_ptr().cast(),
                    bytes.len(),
                    &mut done,
                )
            };
            if status < 0 || done != bytes.len() {
                return Err(format!("NTSTATUS {status:#010x}"));
            }
            Ok(())
        }

        /// The host addresses of the pages of `[address, address + size)` written since their
        /// flags were last cleared, into `pages`, and their flags cleared. Fails for memory
        /// reserved without a write watch.
        pub fn written(
            &self,
            address: u64,
            size: usize,
            pages: &mut Vec<u64>,
        ) -> Result<(), String> {
            pages.clear();
            let page = crate::constants::guest::WATCH_PAGE as usize;
            pages.resize(size.div_ceil(page).max(1), 0);
            let (mut count, mut granularity) = (pages.len(), 0u32);
            // SAFETY: `pages` holds `count` entries for the kernel to fill; it checks the range.
            let status = unsafe {
                NtGetWriteWatch(
                    self.0,
                    RESET,
                    address as usize as *const _,
                    size,
                    pages.as_mut_ptr().cast(),
                    &mut count,
                    &mut granularity,
                )
            };
            if status < 0 {
                pages.clear();
                return Err(format!("NTSTATUS {status:#010x}"));
            }
            pages.truncate(count);
            Ok(())
        }
    }

    impl Drop for ProcessMemory {
        fn drop(&mut self) {
            // SAFETY: the handle was duplicated in `duplicate` and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(windows)]
pub use windows::ProcessMemory;

#[cfg(not(windows))]
pub struct ProcessMemory;

#[cfg(not(windows))]
impl ProcessMemory {
    pub fn open(_child: &std::process::Child) -> Result<Self, String> {
        Err("access to the guest process is implemented for Windows only".to_owned())
    }

    pub fn read(&self, _address: u64, _bytes: &mut [u8]) -> Result<(), String> {
        Err("access to the guest process is implemented for Windows only".to_owned())
    }

    pub fn write(&self, _address: u64, _bytes: &[u8]) -> Result<(), String> {
        Err("access to the guest process is implemented for Windows only".to_owned())
    }

    pub fn written(
        &self,
        _address: u64,
        _size: usize,
        _pages: &mut Vec<u64>,
    ) -> Result<(), String> {
        Err("access to the guest process is implemented for Windows only".to_owned())
    }
}

// The module itself is Windows-only (`services/platform/mod.rs`), so its tests need only `test`.
#[cfg(test)]
#[path = "tests/guest_process.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/write_track.rs"]
mod write_track;
