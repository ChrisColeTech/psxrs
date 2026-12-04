//! Opt-in (`PSXRS_SECTION_SPIKE=1`): the facts F3's design rests on (docs/waves/AUDIT-EXEC.md).
//! (1) What a pagefile section reserved with `SEC_RESERVE` at the guest window's sizes costs the
//! system (commit, paged pool) when created, mapped twice (runner and player), and committed in
//! part; whether a view can be decommitted. (2) Whether a 16 KiB section can be mapped into a
//! placeholder at a 16 KiB (not 64 KiB) boundary. It prints; it asserts only the calls the
//! design needs.

use std::time::Instant;

use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEM_COMMIT, MEM_DECOMMIT, MEM_PRESERVE_PLACEHOLDER,
    MEM_RELEASE, MEM_REPLACE_PLACEHOLDER, MEM_RESERVE, MEM_RESERVE_PLACEHOLDER, MapViewOfFile,
    MapViewOfFile3, PAGE_NOACCESS, PAGE_READWRITE, SEC_RESERVE, UnmapViewOfFile, UnmapViewOfFile2,
    VirtualAlloc, VirtualAlloc2, VirtualFree,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const GIB: u64 = 1 << 30;
const MIB: f64 = 1_048_576.0;

/// System commit and paged pool, in bytes.
fn system() -> (f64, f64) {
    // SAFETY: a plain-data struct the call fills.
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    info.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
    // SAFETY: `info` is writable for `cb` bytes.
    assert_ne!(unsafe { K32GetPerformanceInfo(&mut info, info.cb) }, 0);
    let page = info.PageSize as f64;
    (
        info.CommitTotal as f64 * page,
        info.KernelPaged as f64 * page,
    )
}

fn delta(before: (f64, f64)) -> String {
    let now = system();
    format!(
        "commit {:+.0} MiB, paged pool {:+.1} MiB",
        (now.0 - before.0) / MIB,
        (now.1 - before.1) / MIB
    )
}

fn big_section(size: u64) {
    let start = system();
    let clock = Instant::now();
    // SAFETY: an anonymous pagefile section, reserved only.
    let section = unsafe {
        let (high, low) = ((size >> 32) as u32, size as u32);
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            std::ptr::null(),
            PAGE_READWRITE | SEC_RESERVE,
            high,
            low,
            std::ptr::null(),
        )
    };
    let created = clock.elapsed().as_secs_f64() * 1e3;
    println!(
        "{} GiB section: {created:.2} ms, {}",
        size / GIB,
        delta(start)
    );
    if section.is_null() {
        println!("  refused: {}", std::io::Error::last_os_error());
        return;
    }
    let clock = Instant::now();
    // SAFETY: two whole views of the section, as runner and player would hold.
    let views = unsafe {
        [
            MapViewOfFile(section, FILE_MAP_ALL_ACCESS, 0, 0, 0),
            MapViewOfFile(section, FILE_MAP_ALL_ACCESS, 0, 0, 0),
        ]
    };
    let mapped = clock.elapsed().as_secs_f64() * 1e3;
    println!("  two views: {mapped:.2} ms, {}", delta(start));
    assert!(
        views.iter().all(|view| !view.Value.is_null()),
        "MapViewOfFile"
    );
    let part = 64 << 20;
    let at = views[0].Value as usize + (size / 2) as usize;
    // SAFETY: a range inside the first view.
    let committed = unsafe { VirtualAlloc(at as *const _, part, MEM_COMMIT, PAGE_READWRITE) };
    assert!(!committed.is_null(), "commit in a SEC_RESERVE view");
    for offset in (0..part).step_by(0x1000) {
        // SAFETY: committed above.
        unsafe { ((at + offset) as *mut u8).write_volatile(1) };
    }
    let other = views[1].Value as usize + (size / 2) as usize;
    // SAFETY: the same committed pages through the second view.
    let seen = unsafe { (other as *const u8).read_volatile() };
    println!(
        "  64 MiB committed and written: {}; seen in the other view: {}",
        delta(start),
        seen == 1
    );
    // SAFETY: the same range; a view may refuse this.
    let decommit = unsafe { VirtualFree(at as *mut _, part, MEM_DECOMMIT) };
    let error = std::io::Error::last_os_error();
    println!(
        "  decommit in a view: {}",
        if decommit != 0 {
            "ok".to_owned()
        } else {
            error.to_string()
        }
    );
    for view in views {
        // SAFETY: views mapped above, unmapped once.
        unsafe { UnmapViewOfFile(view) };
    }
    // SAFETY: the section handle made above.
    unsafe { CloseHandle(section) };
    println!("  released: {}", delta(start));
}

/// The guest window as one placeholder; 16 KiB pieces split out at 16 KiB (not 64 KiB)
/// boundaries, each replaced by a view of a 64 KiB section at a 16 KiB section offset (what a
/// partial `UNMAP` leaves: the rest of a mapping, mapped again).
fn small_views() {
    let size = 256 * GIB as usize;
    let start = system();
    let kind = MEM_RESERVE | MEM_RESERVE_PLACEHOLDER;
    // SAFETY: a placeholder reservation of this process, never freed.
    let base = unsafe {
        let none = std::ptr::null_mut();
        VirtualAlloc2(
            none,
            none,
            size,
            kind,
            PAGE_NOACCESS,
            std::ptr::null_mut(),
            0,
        )
    } as usize;
    assert_ne!(base, 0, "placeholder");
    println!("256 GiB placeholder: {}", delta(start));
    // SAFETY: an anonymous 64 KiB section.
    let section = unsafe {
        let none = std::ptr::null();
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            none,
            PAGE_READWRITE,
            0,
            0x10000,
            std::ptr::null(),
        )
    };
    assert!(!section.is_null());
    let mut left = base;
    let pieces = [
        (0x14000usize, 0x4000u64, 0x4000usize),
        (0x24000, 0x8000, 0x4000),
        (0x31000, 0x1000, 0x1000),
    ];
    for (offset, within, size) in pieces {
        let at = base + offset;
        let flags = MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER;
        // SAFETY: splits [left, at) and then [at, at + size) off the placeholder's front.
        let split = unsafe {
            VirtualFree(left as *mut _, at - left, flags);
            VirtualFree(at as *mut _, size, flags)
        };
        left = at + size;
        // SAFETY: maps `size` bytes of the section over the split piece.
        let view = unsafe {
            let (me, none) = (GetCurrentProcess(), std::ptr::null_mut());
            let kind = MEM_REPLACE_PLACEHOLDER;
            MapViewOfFile3(
                section,
                me,
                at as _,
                within,
                size,
                kind,
                PAGE_READWRITE,
                none,
                0,
            )
        };
        let error = std::io::Error::last_os_error();
        let result = if view.Value.is_null() {
            error.to_string()
        } else {
            "ok".to_owned()
        };
        println!(
            "{size:#x}-byte view, window +{offset:#x}, section +{within:#x} (split {split}): {result}"
        );
        if !view.Value.is_null() {
            // SAFETY: the view just made; the placeholder is kept.
            unsafe { UnmapViewOfFile2(GetCurrentProcess(), view, MEM_PRESERVE_PLACEHOLDER) };
        }
    }
    // SAFETY: the section made above.
    unsafe { CloseHandle(section) };
}

#[test]
fn guest_section_spike() {
    if std::env::var_os("PSXRS_SECTION_SPIKE").is_none() {
        return;
    }
    for size in [16 * GIB, 64 * GIB, 256 * GIB] {
        big_section(size);
    }
    small_views();
}
