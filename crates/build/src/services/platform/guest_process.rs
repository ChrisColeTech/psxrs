//! Reading the lifted guest's memory straight from its process. The runner tells `lift-run`
//! the host address of guest address 0 (`BASE`); a guest range is then one `ReadProcessMemory`
//! call instead of hex text over the pipe, which is what makes surfaces and command buffers
//! affordable.

#[cfg(windows)]
mod windows {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{
        CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// A handle of our own to the guest process, kept after the `Child` is gone.
    pub struct ProcessReader(HANDLE);

    // SAFETY: a process handle is a kernel object reference usable from any thread.
    unsafe impl Send for ProcessReader {}
    // SAFETY: `ReadProcessMemory` on one handle may be called concurrently.
    unsafe impl Sync for ProcessReader {}

    impl ProcessReader {
        pub fn open(child: &Child) -> Result<Self, String> {
            let mut handle: HANDLE = std::ptr::null_mut();
            // SAFETY: the child's handle is live for this call and `handle` receives the copy.
            let ok = unsafe {
                let me = GetCurrentProcess();
                let source = child.as_raw_handle();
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
    }

    impl Drop for ProcessReader {
        fn drop(&mut self) {
            // SAFETY: the handle was duplicated in `open` and is closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(windows)]
pub use windows::ProcessReader;

#[cfg(not(windows))]
pub struct ProcessReader;

#[cfg(not(windows))]
impl ProcessReader {
    pub fn open(_child: &std::process::Child) -> Result<Self, String> {
        Err("reading the guest process is implemented for Windows only".to_owned())
    }

    pub fn read(&self, _address: u64, _bytes: &mut [u8]) -> Result<(), String> {
        Err("reading the guest process is implemented for Windows only".to_owned())
    }
}
