//! The runner's side of the opt-in write-tracking bench (`write_track.rs`): the bench starts this
//! test binary again with `PSXRS_WRITE_TRACK_CHILD=<section name>`, and this test then plays the
//! guest process. It maps the shared dirty bitmap, keeps a region whose first write to a page
//! faults into a vectored handler (set the page's bit, make it writable, continue), and answers
//! one command a line on stdin with lines starting `wt ` on stdout. Without the variable it
//! returns at once.

use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use windows_sys::Win32::Foundation::STATUS_ACCESS_VIOLATION;
use windows_sys::Win32::System::Diagnostics::Debug::{
    AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_POINTERS,
};
use windows_sys::Win32::System::Memory::{
    FILE_MAP_ALL_ACCESS, MEM_COMMIT, MEM_RESERVE, MapViewOfFile, OpenFileMappingW,
    PAGE_PROTECTION_FLAGS, PAGE_READONLY, PAGE_READWRITE, VirtualAlloc, VirtualProtect,
};

/// Pages of the faulting region, and of the bitmap's first words that it marks.
pub(super) const FAULT_PAGES: usize = 1024;
pub(super) const PAGE: usize = 0x1000;
/// Run lengths (pages) every protect and look is timed at.
pub(super) const RUNS: [usize; 6] = [1, 4, 16, 64, 256, 1024];
const REPS: usize = 5;

static BASE: AtomicUsize = AtomicUsize::new(0);
static BITMAP: AtomicPtr<AtomicU64> = AtomicPtr::new(std::ptr::null_mut());
static FAULTS: AtomicU64 = AtomicU64::new(0);

/// The handler F2 would add to the runner's: a write to a protected page of the region marks
/// the page and makes it writable; anything else goes on down the chain.
unsafe extern "system" fn on_fault(info: *mut EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the system passes a live record for the exception being dispatched.
    let record = unsafe { &*(*info).ExceptionRecord };
    let base = BASE.load(Ordering::Relaxed);
    let address = record.ExceptionInformation[1];
    let is_write = record.ExceptionInformation[0] == 1;
    if record.ExceptionCode != STATUS_ACCESS_VIOLATION
        || !is_write
        || address < base
        || address >= base + FAULT_PAGES * PAGE
    {
        return 0;
    }
    let page = (address - base) / PAGE;
    // SAFETY: the bitmap view holds far more than FAULT_PAGES bits and lives for the process.
    unsafe { &*BITMAP.load(Ordering::Relaxed).add(page / 64) }
        .fetch_or(1 << (page % 64), Ordering::Release);
    FAULTS.fetch_add(1, Ordering::Relaxed);
    let mut old: PAGE_PROTECTION_FLAGS = 0;
    let start = (base + page * PAGE) as *const _;
    // SAFETY: one page of the region this process committed.
    unsafe { VirtualProtect(start, PAGE, PAGE_READWRITE, &mut old) };
    EXCEPTION_CONTINUE_EXECUTION
}

fn protect(base: usize, pages: usize, protection: PAGE_PROTECTION_FLAGS) {
    let mut old: PAGE_PROTECTION_FLAGS = 0;
    // SAFETY: a run inside the region this process committed.
    let ok = unsafe { VirtualProtect(base as *const _, pages * PAGE, protection, &mut old) };
    assert_ne!(ok, 0, "VirtualProtect");
}

/// Writes the first byte of each of `pages` pages from `base`, `stride` pages apart.
fn touch(base: usize, pages: usize, stride: usize) {
    for page in 0..pages {
        let at = (base + page * stride * PAGE) as *mut u8;
        // SAFETY: committed memory of this process (the region, or the host's watched one).
        unsafe { at.write_volatile(at.read_volatile().wrapping_add(1)) };
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// (b): ns per first-write fault, net of the same writes without faults; then the in-process
/// protect cost per run length.
fn fault_costs(base: usize, out: &mut impl Write) {
    let (mut faulted, mut plain) = (Vec::new(), Vec::new());
    for _ in 0..REPS {
        protect(base, FAULT_PAGES, PAGE_READONLY);
        let before = FAULTS.load(Ordering::Relaxed);
        let start = Instant::now();
        touch(base, FAULT_PAGES, 1);
        faulted.push(start.elapsed().as_secs_f64() * 1e9 / FAULT_PAGES as f64);
        assert_eq!(FAULTS.load(Ordering::Relaxed) - before, FAULT_PAGES as u64);
        let start = Instant::now();
        touch(base, FAULT_PAGES, 1);
        plain.push(start.elapsed().as_secs_f64() * 1e9 / FAULT_PAGES as f64);
    }
    let fault = median(faulted) - median(plain);
    writeln!(out, "wt fault {fault:.0}").unwrap();
    for run in RUNS {
        let calls = 400;
        let mut times = Vec::new();
        for _ in 0..REPS {
            let start = Instant::now();
            for _ in 0..calls / 2 {
                protect(base, run, PAGE_READONLY);
                protect(base, run, PAGE_READWRITE);
            }
            times.push(start.elapsed().as_secs_f64() * 1e9 / f64::from(calls));
        }
        writeln!(out, "wt protect {run} {:.0}", median(times)).unwrap();
    }
}

/// Faults over the whole region again and again for `ms` milliseconds; returns the faults.
fn spin(base: usize, ms: u64) -> u64 {
    let start = Instant::now();
    let before = FAULTS.load(Ordering::Relaxed);
    while start.elapsed().as_millis() < u128::from(ms) {
        protect(base, FAULT_PAGES, PAGE_READONLY);
        touch(base, FAULT_PAGES, 1);
    }
    FAULTS.load(Ordering::Relaxed) - before
}

#[test]
fn runner_side() {
    let Some(name) = std::env::var_os("PSXRS_WRITE_TRACK_CHILD") else {
        return;
    };
    let wide: Vec<u16> = name.to_string_lossy().encode_utf16().chain([0]).collect();
    // SAFETY: a NUL-terminated name; the host created the section before starting us.
    let section = unsafe { OpenFileMappingW(FILE_MAP_ALL_ACCESS, 0, wide.as_ptr()) };
    assert!(!section.is_null(), "OpenFileMappingW");
    // SAFETY: a view of the whole section, kept for the process's life.
    let view = unsafe { MapViewOfFile(section, FILE_MAP_ALL_ACCESS, 0, 0, 0) };
    assert!(!view.Value.is_null(), "MapViewOfFile");
    BITMAP.store(view.Value.cast(), Ordering::Relaxed);
    let size = FAULT_PAGES * PAGE;
    // SAFETY: a new allocation at an address the system picks, never freed.
    let base = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            size,
            MEM_RESERVE | MEM_COMMIT,
            PAGE_READWRITE,
        )
    } as usize;
    assert_ne!(base, 0, "VirtualAlloc");
    BASE.store(base, Ordering::Relaxed);
    // SAFETY: a handler with the system's signature, first in the chain, never removed.
    assert!(!unsafe { AddVectoredExceptionHandler(1, Some(on_fault)) }.is_null());
    let mut out = std::io::stdout().lock();
    writeln!(out, "wt region {base:x} {FAULT_PAGES}").unwrap();
    out.flush().unwrap();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["fault"] => fault_costs(base, &mut out),
            ["touch", at, pages, stride] => touch(
                usize::from_str_radix(at, 16).unwrap(),
                pages.parse().unwrap(),
                stride.parse().unwrap(),
            ),
            ["spin", ms] => writeln!(out, "wt spun {}", spin(base, ms.parse().unwrap())).unwrap(),
            _ => panic!("unknown command {line}"),
        }
        writeln!(out, "wt ok").unwrap();
        out.flush().unwrap();
    }
}
