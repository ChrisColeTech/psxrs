//! A tick of about a millisecond for `PSXRS_LIFT_SAMPLE` that leaves the machine's timer
//! resolution alone: a high-resolution waitable timer, not `timeBeginPeriod`, which would change
//! how long the guest's own sleeps take.

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
        TIMER_ALL_ACCESS, WaitForSingleObject,
    };

    fn failed(what: &str) -> String {
        format!("{what}: {}", std::io::Error::last_os_error())
    }

    /// A periodic high-resolution timer.
    pub struct Ticker(HANDLE);

    // SAFETY: a timer handle is a kernel object reference usable from any thread.
    unsafe impl Send for Ticker {}

    impl Ticker {
        pub fn every(micros: u32) -> Result<Self, String> {
            let flags = CREATE_WAITABLE_TIMER_HIGH_RESOLUTION;
            // SAFETY: an unnamed timer with default security; the handle is checked.
            let timer = unsafe {
                CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), flags, TIMER_ALL_ACCESS)
            };
            if timer.is_null() {
                return Err(failed("CreateWaitableTimerExW"));
            }
            let ticker = Self(timer);
            // relative, in 100-ns units; the period is whole milliseconds
            let due = -(i64::from(micros) * 10);
            let period = (micros / 1000).max(1) as i32;
            // SAFETY: `due` is readable; no completion routine.
            let ok = unsafe { SetWaitableTimer(timer, &due, period, None, std::ptr::null(), 0) };
            if ok == 0 {
                return Err(failed("SetWaitableTimer"));
            }
            Ok(ticker)
        }

        pub fn wait(&self) {
            // SAFETY: the handle is live.
            unsafe { WaitForSingleObject(self.0, INFINITE) };
        }
    }

    impl Drop for Ticker {
        fn drop(&mut self) {
            // SAFETY: created in `every` and closed once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

#[cfg(windows)]
pub use windows::Ticker;
