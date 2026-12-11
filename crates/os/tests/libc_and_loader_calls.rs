#![allow(clippy::expect_used)]

//! Kernel calls a title's start-up, loader and C library make: the direct memory query, the
//! timed mutex lock, thread names, time conversion, and changes to files by path.

#[path = "support/title.rs"]
mod title;

use std::sync::Arc;
use std::time::{Duration, Instant};

use title::{STARTED, Title};

const KERNEL: &str = "libkernel";
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const PAGE: u64 = 0x4000;
const OUT: u64 = 0x1100;
const OUTSIDE: u64 = 0x9_0000;

fn word(title: &Title, address: u64) -> u64 {
    u64::from_le_bytes(title.get(address))
}

/// The allocation at an offset or (flag 1) after it, its end over neighbours of its type.
#[test]
fn a_direct_memory_query_finds_the_allocation_and_its_end() {
    const ACCESS: u64 = 0x8002_000d;
    let title = Title::new();
    let size = title.call(KERNEL, "pO96TwzOm5E", &[]);
    let allocate = |start, kind| {
        let end = start + PAGE;
        let result = title.call(KERNEL, "rTXw65xmLIA", &[start, end, PAGE, 0, kind, OUT]);
        assert_eq!(result, 0);
    };
    // type 3 at pages 2 and 3, type 5 at 4, then a gap and type 3 at 6
    for (page, kind) in [(2, 3), (3, 3), (4, 5), (6, 3)] {
        allocate(page * PAGE, kind);
    }
    let query = |offset, flags| {
        let result = title.call(KERNEL, "BHouLQzh0X0", &[offset, flags, OUT, 24]);
        let kind = u32::from_le_bytes(title.get(OUT + 16));
        (result, word(&title, OUT), word(&title, OUT + 8), kind)
    };
    assert_eq!(query(2 * PAGE + 1, 0), (0, 2 * PAGE, 4 * PAGE, 3));
    assert_eq!(query(3 * PAGE, 0), (0, 3 * PAGE, 4 * PAGE, 3));
    assert_eq!(query(0, 1), (0, 2 * PAGE, 4 * PAGE, 3));
    assert_eq!(query(5 * PAGE, 1), (0, 6 * PAGE, 7 * PAGE, 3));
    for (offset, flags) in [(0, 0), (5 * PAGE, 0), (7 * PAGE, 1), (size, 1)] {
        assert_eq!(query(offset, flags).0, ACCESS, "{offset:#x} {flags}");
    }
    assert_eq!(query(u64::MAX, 0).0, INVALID);
    assert_eq!(query(2 * PAGE, 2).0, INVALID);
    let raw = |info, size| title.call(KERNEL, "BHouLQzh0X0", &[2 * PAGE, 0, info, size]);
    assert_eq!((raw(0, 24), raw(OUT, 0)), (INVALID, INVALID));
    assert_eq!(raw(OUTSIDE, 24), FAULT);
    title.put(OUT, &[0xff; 24]);
    assert_eq!(raw(OUT, 8), 0);
    assert_eq!(word(&title, OUT + 8), u64::MAX, "past the caller's size");
}

/// A free mutex is taken; a held one, the caller's own included, times out no earlier than
/// asked; a recursive one is taken again by its owner.
#[test]
fn a_timed_lock_waits_and_then_times_out() {
    const TIMED: &str = "IafI2PxcPnQ";
    const TIMED_OUT: u64 = 0x8002_003c;
    let title = Title::new();
    let timed = |thread, micros| title.call_on(thread, KERNEL, TIMED, &[OUT, micros]);
    assert_eq!(timed(1, 0), 0);
    for thread in [1, 2] {
        assert_eq!(timed(thread, 0), TIMED_OUT);
        let start = Instant::now();
        assert_eq!(timed(thread, 3000), TIMED_OUT);
        assert!(start.elapsed() >= Duration::from_micros(3000));
    }
    // the second thread gets it when the first lets it go
    std::thread::scope(|scope| {
        let second = scope.spawn(|| timed(2, 20_000_000));
        std::thread::sleep(Duration::from_millis(10));
        assert_eq!(title.call(KERNEL, "tn3VlD0hG60", &[OUT]), 0);
        assert_eq!(second.join().expect("second"), 0);
    });
    assert_eq!(timed(1, 0), TIMED_OUT);
    assert_eq!(title.call(KERNEL, TIMED, &[0, 0]), INVALID);

    let (attribute, mutex) = (0x1200, 0x1210);
    assert_eq!(title.call(KERNEL, "F8bUHwAG284", &[attribute]), 0);
    assert_eq!(title.call(KERNEL, "iMp8QpE+XO4", &[attribute, 2]), 0);
    assert_eq!(title.call(KERNEL, "cmo1RIYva9o", &[mutex, attribute]), 0);
    for _ in 0..2 {
        assert_eq!(title.call(KERNEL, TIMED, &[mutex, 0]), 0);
    }
}

/// A thread's name is the one it was created with until it is renamed, and gone when it ends.
#[test]
fn a_thread_has_the_name_it_was_given() {
    const GET: &str = "How7B8Oet6k";
    const NO_SUCH_THREAD: u64 = 0x8002_0003;
    let title = Title::new();
    title.put(0x1200, &[b"loader\0", [0u8; 25].as_slice()].concat());
    let name = |thread| {
        title.put(OUT, &[0xff; 32]);
        (title.call(KERNEL, GET, &[thread, OUT]), title.get::<7>(OUT))
    };
    let create = [0x1280, 0, 0x4000, 0, 0x1200];
    assert_eq!(title.call(KERNEL, "6UgtwV+0zb4", &create), 0);
    assert_eq!(name(STARTED), (0, *b"loader\0"));
    title.put(0x1200, b"reader\0");
    let rename = title.call(KERNEL, "GBUY7ywdULE", &[STARTED, 0x1200]);
    assert_eq!((rename, name(STARTED)), (0, (0, *b"reader\0")));
    assert_eq!(name(1), (0, *b"MainThr"));
    assert_eq!(title.call(KERNEL, GET, &[STARTED, 0]), FAULT);
    assert_eq!(name(9).0, NO_SUCH_THREAD);
    assert_eq!(title.call(KERNEL, "onNY9Byn-W8", &[STARTED, 0]), 0);
    assert_eq!(name(STARTED).0, NO_SUCH_THREAD);
}

/// Through the host's own zone: each call's outputs agree with each other, and a local time
/// converts back to where it came from, in January and in July.
// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn a_time_converts_to_local_and_back() {
    let title = Title::new();
    let (local, record, daylight, zone, utc, amount) =
        (0x1100, 0x1110, 0x1120, 0x1130, 0x1140, 0x1150);
    for time in [1_736_900_000u64, 1_752_600_000] {
        let outputs = [time, local, record, daylight];
        assert_eq!(title.call(KERNEL, "-o5uEDpN+oY", &outputs), 0);
        let shown = word(&title, local);
        let east = i32::from_le_bytes(title.get(record + 8));
        let summer = i32::from_le_bytes(title.get(record + 12));
        assert_eq!(word(&title, record), time);
        assert_eq!(word(&title, daylight), summer as u64);
        assert_eq!(shown as i64 - time as i64, i64::from(east + summer));

        let outputs = [shown, 0, utc, zone, amount];
        assert_eq!(title.call(KERNEL, "0NTHN1NKONI", &outputs), 0);
        assert_eq!(word(&title, utc), time);
        assert_eq!(i32::from_le_bytes(title.get(zone)), -east / 60);
        let flag = i32::from_le_bytes(title.get(zone + 4));
        assert_eq!(flag, if summer == 0 { 0 } else { 4 });
        let whole = i32::from_le_bytes(title.get(amount));
        assert!(summer == 0 || summer == whole, "{summer} of {whole}");
    }
    assert_eq!(title.call(KERNEL, "0NTHN1NKONI", &[0, 0, utc, 0]), INVALID);
    assert_eq!(title.call(KERNEL, "-o5uEDpN+oY", &[0, OUTSIDE]), FAULT);
}

/// `sceKernelTruncate` cuts and extends a file on a mount that takes writes; `rmdir` removes an
/// empty directory and reports a failure as -1 with errno.
#[test]
fn files_are_resized_and_directories_removed_by_path() {
    let root = std::env::temp_dir().join(format!("psxrs-truncate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("save/dir")).expect("folders");
    let file = root.join("save/data.bin");
    std::fs::write(&file, b"0123456789").expect("file");
    let vfs = os::Vfs::new(root.clone());
    let store = Arc::new(os::HostStore::new(root.join("save")));
    assert!(vfs.add_mount("/savedata0", store).expect("mount"));
    let mut title = Title::new();
    os::register_files(&mut title.registry, vfs).expect("files");
    let call = |nid, path: &str, length| {
        title.put(0x1200, &[0; 0x100]);
        title.put(0x1200, path.as_bytes());
        title.call(KERNEL, nid, &[0x1200, length])
    };
    const TRUNCATE: &str = "WlyEA-sLDf0";
    assert_eq!(call(TRUNCATE, "/savedata0/data.bin", 4), 0);
    assert_eq!(std::fs::read(&file).expect("cut"), b"0123");
    assert_eq!(call(TRUNCATE, "/savedata0/data.bin", 6), 0);
    assert_eq!(std::fs::read(&file).expect("extended"), b"0123\0\0");
    let refused = [
        ("/savedata0/data.bin", u64::MAX, INVALID),
        ("/savedata0/none.bin", 1, 0x8002_0002),
        ("/savedata0/dir", 1, 0x8002_0015),
        ("/app0/save/data.bin", 1, 0x8002_001e),
    ];
    for (path, length, code) in refused {
        assert_eq!(call(TRUNCATE, path, length), code, "{path}");
    }
    assert_eq!(title.call(KERNEL, TRUNCATE, &[0, 1]), FAULT);

    assert_eq!(call("c7ZnT7V1B98", "/savedata0/dir", 0), 0);
    assert!(!root.join("save/dir").exists());
    assert_eq!(call("c7ZnT7V1B98", "/savedata0/dir", 0), u64::MAX);
    assert_eq!(u32::from_le_bytes(title.get(0x1030)), 2, "errno");
    std::fs::remove_dir_all(&root).expect("remove");
}
