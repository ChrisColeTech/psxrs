//! Opt-in (`PSXRS_WRITE_TRACK_BENCH=1`, run with `--release`): docs/12 P1, the Windows costs of
//! F2. This process plays the player; `write_track_child.rs` plays the runner. It times (a)
//! today's cross-process `NtGetWriteWatch` look per run length, clean and with every 8th page
//! written; (b) a first-write fault into a vectored handler that marks a shared bitmap and
//! unprotects, and the runner's own re-protect; (b') the player's re-arm with `VirtualProtectEx`;
//! (c) a bitmap look here over the section the runner marks, idle and while it faults. Then it
//! prints the per-frame model for Neptunia (docs/waves/AUDIT-EXEC.md). It asserts only that
//! every mechanism works.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEM_COMMIT, MEM_RESERVE, MapViewOfFile,
    PAGE_PROTECTION_FLAGS, PAGE_READONLY, PAGE_READWRITE, VirtualAllocEx, VirtualProtectEx,
};

use super::super::ProcessMemory;
use super::child::{FAULT_PAGES, PAGE, RUNS};
use super::measure::{Runner, any_marked, checks, median, time};

/// winnt.h's `MEM_WRITE_WATCH`.
const MEM_WRITE_WATCH: u32 = 0x0020_0000;
/// A bitmap of 4 Mi pages (16 GiB at 4 KiB) that the idle looks are spread over.
const BITMAP_BYTES: usize = 512 << 10;

/// A named pagefile section of BITMAP_BYTES and this process's view of it, as words.
fn bitmap(name: &str) -> &'static [AtomicU64] {
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: a pagefile-backed section under a NUL-terminated name, kept for the process.
    let section = unsafe {
        let (none, size) = (std::ptr::null(), BITMAP_BYTES as u32);
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            none,
            PAGE_READWRITE,
            0,
            size,
            wide.as_ptr(),
        )
    };
    assert!(!section.is_null(), "CreateFileMappingW");
    // SAFETY: a view of the whole section, kept for the process's life.
    let view = unsafe { MapViewOfFile(section, FILE_MAP_ALL_ACCESS, 0, 0, 0) };
    assert!(!view.Value.is_null());
    // SAFETY: BITMAP_BYTES of zeroed, page-aligned memory shared with the runner, never unmapped.
    unsafe { std::slice::from_raw_parts(view.Value.cast(), BITMAP_BYTES / 8) }
}

#[test]
fn write_tracking_bench() {
    if std::env::var_os("PSXRS_WRITE_TRACK_BENCH").is_none() {
        return;
    }
    let name = format!("Local\\psxrs-write-track-{}", std::process::id());
    let bitmap = bitmap(&name);
    let path = module_path!().split_once("::").unwrap().1;
    let child_test = format!("{}child::runner_side", path.strip_suffix("bench").unwrap());
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([&child_test, "--exact", "--nocapture", "--test-threads=1"])
        .env("PSXRS_WRITE_TRACK_CHILD", &name)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let process = child.as_raw_handle();
    let memory = ProcessMemory::open(&child).unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let input = child.stdin.take().unwrap();
    let mut runner = Runner { input, lines };
    let region = runner.region();

    // (a) today's look, across processes.
    let kind = MEM_RESERVE | MEM_COMMIT | MEM_WRITE_WATCH;
    // SAFETY: a new write-watched region in the runner, at an address the system picks.
    let watched =
        unsafe { VirtualAllocEx(process, std::ptr::null(), 4096 * PAGE, kind, PAGE_READWRITE) };
    assert!(!watched.is_null(), "VirtualAllocEx");
    let watched = watched as u64;
    let mut pages = Vec::new();
    println!("(a) cross-process NtGetWriteWatch look, ns: pages, clean, every 8th written");
    let mut looks = Vec::new();
    for run in RUNS {
        let size = run * PAGE;
        let clean = time(2_000, |_| {
            memory.written(watched, size, &mut pages).unwrap()
        });
        let written = run.div_ceil(8);
        let dirty = (0..200).map(|_| {
            runner.ask(&format!("touch {watched:x} {written} 8"));
            let start = Instant::now();
            memory.written(watched, size, &mut pages).unwrap();
            let ns = start.elapsed().as_secs_f64() * 1e9;
            assert_eq!(pages.len(), written);
            ns
        });
        let dirty = median(dirty.collect());
        println!("{run}, {clean:.0}, {dirty:.0}");
        looks.push(clean);
    }

    // (b) the runner's fault and re-protect.
    let said = runner.ask("fault");
    println!("(b) runner side, ns: {}", said.join("; "));
    let fault: f64 = said[0].strip_prefix("fault ").unwrap().parse().unwrap();
    assert!(
        any_marked(bitmap, 0, FAULT_PAGES),
        "the runner's marks are not seen here"
    );
    bitmap
        .iter()
        .for_each(|word| word.store(0, Ordering::Relaxed));

    // (b') the player's re-arm.
    println!("(b') player VirtualProtectEx re-arm, ns per call: pages, ns");
    let mut rearms = Vec::new();
    for run in RUNS {
        let mut old: PAGE_PROTECTION_FLAGS = 0;
        let ns = time(400, |call| {
            let to = [PAGE_READONLY, PAGE_READWRITE][call as usize % 2];
            // SAFETY: a run of the runner's committed region; it is left read-write.
            let ok = unsafe { VirtualProtectEx(process, region as _, run * PAGE, to, &mut old) };
            assert_ne!(ok, 0);
        });
        println!("{run}, {ns:.0}");
        rearms.push(ns);
    }

    // (c) the bitmap look, idle, then while the runner faults into the same words.
    let idle = checks(bitmap, BITMAP_BYTES * 8);
    writeln!(runner.input, "spin 3000").unwrap();
    runner.input.flush().unwrap();
    let busy = checks(bitmap, FAULT_PAGES);
    let spun = runner.until_ok().join("");
    println!("(c) bitmap look, ns: pages, idle, runner faulting ({spun})");
    for (index, run) in RUNS.iter().enumerate() {
        println!("{run}, {:.1}, {:.1}", idle[index], busy[index]);
    }
    let Runner { input, lines } = runner;
    drop(input);
    lines.for_each(drop);
    assert!(child.wait().unwrap().success());
    super::model::print(&looks, &busy, fault, &rearms);
}
