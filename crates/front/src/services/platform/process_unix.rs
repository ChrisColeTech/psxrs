//! This machine's process CPU time and memory for the metrics CSV: the non-Windows counterpart of
//! `process.rs`. macOS has no `GetProcessTimes`/`GetProcessMemoryInfo`; `getrusage` supplies the CPU
//! time, and the resident high-water mark (bytes on macOS) stands in for the private set until the
//! macOS backend reads `proc_pid_rusage` (docs/13 §4.4).

/// The process's CPU time in seconds (user and system), for the metrics' `cpu_percent`.
pub fn cpu_seconds() -> f64 {
    let usage = usage();
    timeval(&usage.ru_utime) + timeval(&usage.ru_stime)
}

/// The process's memory in MiB, for the metrics' `private_mb`. `ru_maxrss` is the resident
/// high-water mark in bytes on macOS, not the private committed set the Windows arm reports.
pub fn private_mb() -> f64 {
    usage().ru_maxrss as f64 / 1_048_576.0
}

fn usage() -> libc::rusage {
    // SAFETY: `usage` is plain data; zero is a valid value before the call fills it.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: plain call; on failure the zeroed struct reads as zero time and memory, matching
    // the Windows arm, which does not check `GetProcessTimes` either.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    usage
}

fn timeval(time: &libc::timeval) -> f64 {
    time.tv_sec as f64 + time.tv_usec as f64 / 1_000_000.0
}
