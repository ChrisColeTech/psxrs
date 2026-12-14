//! Raw Windows counter and ticks per second. Never substitute another epoch.

#[cfg(windows)]
pub(crate) fn performance_counter() -> Option<(u64, u64)> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryPerformanceFrequency(value: *mut i64) -> i32;
        fn QueryPerformanceCounter(value: *mut i64) -> i32;
    }

    let (mut ticks, mut hz) = (0, 0);
    // SAFETY: Each call writes one LARGE_INTEGER to a live, aligned 64-bit slot.
    let ok = unsafe {
        QueryPerformanceFrequency(&mut hz) != 0 && QueryPerformanceCounter(&mut ticks) != 0
    };
    (ok && ticks >= 0 && hz > 0).then_some((ticks as u64, hz as u64))
}

#[cfg(not(windows))]
pub(crate) fn performance_counter() -> Option<(u64, u64)> {
    None
}
