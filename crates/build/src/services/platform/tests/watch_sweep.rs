//! Opt-in (`PSXRS_WATCH_SWEEP=1`, run with `--release`): the docs/09 §6.2 program-watch sweep.
//! For each size from 256 B to 128 KiB, five repetitions, the median cost of what a kept
//! program's use does today (read the bytes again and compare them) against one write-watch
//! look over the same range. Same-process (`ProcessMemory` on this process): the runner's
//! cross-process calls cost more, for both. It prints; it asserts only that both work.

use std::time::Instant;

use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::super::ProcessMemory;

/// winnt.h's `MEM_WRITE_WATCH`, which the runner reserves guest memory with
/// (`runner_image_c.rs`); windows-sys doesn't name it.
const MEM_WRITE_WATCH: u32 = 0x0020_0000;
const REGION: usize = 256 << 10;
const CALLS: u32 = 2_000;

fn median(mut times: Vec<f64>) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

#[test]
fn program_watch_sweep() {
    if std::env::var_os("PSXRS_WATCH_SWEEP").is_none() {
        return;
    }
    let kind = MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH;
    // SAFETY: a fresh write-watched region the system places; released below.
    let base = unsafe { VirtualAlloc(std::ptr::null(), REGION, kind, PAGE_READWRITE) };
    assert!(!base.is_null());
    // SAFETY: the pseudo-handle is always live.
    let memory = ProcessMemory::duplicate(unsafe { GetCurrentProcess() }).expect("handle");
    let address = base as u64;
    let mut pages = Vec::with_capacity(REGION / 0x1000);
    println!("bytes, read+compare µs, look µs (median of 5 × {CALLS})");
    let mut size = 256;
    while size <= 128 << 10 {
        let held = vec![0u8; size];
        let mut now = vec![0u8; size];
        let mut reads = Vec::new();
        let mut looks = Vec::new();
        for _ in 0..5 {
            let start = Instant::now();
            for _ in 0..CALLS {
                memory.read(address, &mut now).expect("read");
                assert!(now == held);
            }
            reads.push(start.elapsed().as_secs_f64() * 1e6 / f64::from(CALLS));
            let start = Instant::now();
            for _ in 0..CALLS {
                memory.written(address, size, &mut pages).expect("look");
            }
            looks.push(start.elapsed().as_secs_f64() * 1e6 / f64::from(CALLS));
        }
        println!("{size}, {:.2}, {:.2}", median(reads), median(looks));
        size *= 2;
    }
    // SAFETY: the region allocated above, released whole; nothing points into it.
    assert_ne!(unsafe { VirtualFree(base, 0, MEM_RELEASE) }, 0);
}
