//! What `PSXRS_LIFT_SAMPLE` needs from Windows: the threads of the guest process with their TEBs,
//! and a thread's RIP taken while it is suspended. Its tick is `ticker.rs`.

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        CONTEXT, CONTEXT_CONTROL_AMD64, GetThreadContext,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{
        OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION,
        THREAD_SUSPEND_RESUME,
    };

    #[link(name = "ntdll")]
    unsafe extern "system" {
        /// With class 0 (`ThreadBasicInformation`): the thread's TEB address, among others.
        fn NtQueryInformationThread(
            thread: HANDLE,
            class: u32,
            information: *mut c_void,
            length: u32,
            returned: *mut u32,
        ) -> i32;
    }

    /// `THREAD_BASIC_INFORMATION`, as the kernel fills it on x64.
    #[repr(C)]
    #[derive(Default)]
    struct BasicInformation {
        exit_status: i32,
        teb: u64,
        process: u64,
        thread: u64,
        affinity: u64,
        priority: i32,
        base_priority: i32,
    }

    /// `CONTEXT` must be 16-byte aligned for `GetThreadContext`.
    #[repr(C, align(16))]
    struct Aligned(CONTEXT);

    fn failed(what: &str) -> String {
        format!("{what}: {}", std::io::Error::last_os_error())
    }

    /// One OS thread of a process: its id and its TEB.
    pub struct ThreadInfo {
        pub id: u32,
        pub teb: u64,
    }

    /// A thread opened to be sampled; closed when dropped.
    pub struct SampledThread(HANDLE);

    // SAFETY: a thread handle is a kernel object reference usable from any thread.
    unsafe impl Send for SampledThread {}

    impl SampledThread {
        pub fn open(id: u32) -> Result<Self, String> {
            let access = THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION;
            // SAFETY: plain call; a null handle is checked.
            let handle = unsafe { OpenThread(access, 0, id) };
            if handle.is_null() {
                return Err(failed(&format!("OpenThread {id}")));
            }
            Ok(Self(handle))
        }

        /// Suspends the thread, reads its RIP and resumes it. Nothing is allocated or locked
        /// while it is suspended: it may hold the heap's lock.
        pub fn rip(&self) -> Result<u64, String> {
            // SAFETY: the handle is live; a failed suspend is checked before anything else.
            if unsafe { SuspendThread(self.0) } == u32::MAX {
                return Err(failed("SuspendThread"));
            }
            // SAFETY: CONTEXT is plain data; zero is a valid value before the flags are set.
            let mut context: Aligned = unsafe { std::mem::zeroed() };
            context.0.ContextFlags = CONTEXT_CONTROL_AMD64;
            // SAFETY: `context` is aligned and writable; the thread is suspended, so the call
            // returns once the suspension has taken effect.
            let read = unsafe { GetThreadContext(self.0, &mut context.0) };
            // SAFETY: resumes the suspension made above, whatever the read did.
            let resumed = unsafe { ResumeThread(self.0) };
            if read == 0 {
                return Err(failed("GetThreadContext"));
            }
            if resumed == u32::MAX {
                return Err(failed("ResumeThread"));
            }
            Ok(context.0.Rip)
        }

        fn info(&self, id: u32) -> Result<ThreadInfo, String> {
            let mut basic = BasicInformation::default();
            let size = std::mem::size_of::<BasicInformation>() as u32;
            // SAFETY: `basic` is writable for `size` bytes, the layout of class 0 on x64.
            let status = unsafe {
                NtQueryInformationThread(self.0, 0, (&raw mut basic).cast(), size, &mut 0)
            };
            if status < 0 {
                return Err(format!("NtQueryInformationThread {id}: {status:#010x}"));
            }
            Ok(ThreadInfo { id, teb: basic.teb })
        }
    }

    impl Drop for SampledThread {
        fn drop(&mut self) {
            // SAFETY: opened in `open` and closed once.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Every thread of process `pid` that can be opened, with its TEB.
    pub fn threads_of(pid: u32) -> Result<Vec<ThreadInfo>, String> {
        // SAFETY: plain call; the result is checked.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(failed("CreateToolhelp32Snapshot"));
        }
        // SAFETY: THREADENTRY32 is plain data; its size field is set before use.
        let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
        let mut found = Vec::new();
        // SAFETY: `snapshot` is live and `entry` is writable with its size set.
        let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while more {
            if entry.th32OwnerProcessID == pid {
                let id = entry.th32ThreadID;
                // a thread that ended since the snapshot is skipped
                if let Ok(info) = SampledThread::open(id).and_then(|thread| thread.info(id)) {
                    found.push(info);
                }
            }
            // SAFETY: as for `Thread32First`.
            more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        // SAFETY: the snapshot is closed once.
        unsafe { CloseHandle(snapshot) };
        Ok(found)
    }

    /// The calling thread's OS id.
    #[cfg(test)]
    pub fn current_thread_id() -> u32 {
        // SAFETY: plain call without arguments.
        unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() }
    }
}

/// The time-stamp counter, the clock that lifted code's `rdtsc` reads too.
#[cfg(target_arch = "x86_64")]
pub fn ticks() -> u64 {
    // SAFETY: `rdtsc` reads a counter; every x86-64 processor has it.
    #[allow(unused_unsafe)]
    unsafe {
        core::arch::x86_64::_rdtsc()
    }
}

/// The same clock on Apple silicon: `mach_absolute_time`, the monotonic counter the lifted
/// `rdtsc` and `os`'s `read_tsc` read too (docs/13 §2.2 item 1).
#[cfg(not(target_arch = "x86_64"))]
pub fn ticks() -> u64 {
    // SAFETY: `mach_absolute_time` takes no arguments and returns the monotonic counter.
    unsafe { mach_absolute_time() }
}

#[cfg(not(target_arch = "x86_64"))]
unsafe extern "C" {
    fn mach_absolute_time() -> u64;
}

#[cfg(all(test, windows))]
pub use windows::current_thread_id;
#[cfg(windows)]
pub use windows::{SampledThread, threads_of};

#[cfg(test)]
#[cfg(windows)]
#[path = "tests/thread_sample.rs"]
mod tests;
