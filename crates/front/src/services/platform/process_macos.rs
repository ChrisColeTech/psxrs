//! This machine's process CPU time and memory for the metrics CSV: the macOS counterpart of
//! `process.rs`. CPU time is `getrusage(RUSAGE_SELF)` (macOS has no `RUSAGE_THREAD`, docs/13
//! §0.2); private memory is the physical footprint from `proc_pid_rusage(RUSAGE_INFO_V2)`, a
//! closer analogue of the Windows private committed set than the resident high-water mark.
//! There is nothing to suppress for a test run here (no Windows error dialogs or console).

/// No console or error-mode to suppress on macOS: a test run has nothing to quiet.
pub fn prepare_test_run() -> Result<(), String> {
    Ok(())
}

/// The process's CPU time in seconds (user and system), for the metrics' `cpu_percent`.
pub fn cpu_seconds() -> f64 {
    let usage = usage();
    timeval(&usage.ru_utime) + timeval(&usage.ru_stime)
}

/// The process's footprint in MiB (its dirty, non-purgeable resident pages: the closest macOS
/// measure of the private set the Windows arm reports).
pub fn private_mb() -> f64 {
    footprint() as f64 / 1_048_576.0
}

fn usage() -> libc::rusage {
    // SAFETY: plain output data; zero is a valid value before the call fills it.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: plain call; on failure the zeroed struct reads as zero time, matching the Windows
    // arm, which does not check `GetProcessTimes` either.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage
}

/// The physical footprint in bytes, from `proc_pid_rusage`; 0 when the query fails.
fn footprint() -> u64 {
    // SAFETY: zeroed output buffer sized for the V2 flavor.
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    // SAFETY: the pid names this process; the buffer size matches `RUSAGE_INFO_V2`. On failure
    // the zeroed struct reads as 0, matching the Windows arm's unchecked `GetProcessMemoryInfo`.
    let ok = unsafe {
        libc::proc_pid_rusage(
            std::process::id() as libc::c_int,
            libc::RUSAGE_INFO_V2,
            (&mut info as *mut libc::rusage_info_v2).cast(),
        )
    };
    if ok == 0 { info.ri_phys_footprint } else { 0 }
}

fn timeval(time: &libc::timeval) -> f64 {
    time.tv_sec as f64 + time.tv_usec as f64 / 1_000_000.0
}
