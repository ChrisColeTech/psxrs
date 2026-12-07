#![allow(clippy::expect_used)]

//! The libkernel calls a PS5 title's libc adds: the segment table match, libkernel's empty text
//! range, `getrusage`, `signal`'s previous handler, an attribute's stack address, and `chmod`
//! and `utimes` on a mount that takes writes.

#[path = "support/title.rs"]
mod title;

use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use title::Title;

const KERNEL: &str = "libkernel";

fn errno(title: &Title) -> u32 {
    u32::from_le_bytes(title.get(0x1030))
}

#[test]
fn a_segment_table_matches_executable_segments_only() {
    let title = Title::new();
    let info = 0x1100u64;
    let segment = |index: u64, start: u64, size: u32, protection: u32| {
        let at = info + 352 + index * 16;
        title.put(at, &start.to_le_bytes());
        title.put(at + 8, &size.to_le_bytes());
        title.put(at + 12, &protection.to_le_bytes());
    };
    segment(0, 0x10_0000, 0x1000, 5);
    segment(1, 0x20_0000, 0x1000, 3);
    title.put(info + 416, &2u32.to_le_bytes());
    let matches = |address| title.call(KERNEL, "Fjc4-n1+y2g", &[info, address]);
    assert_eq!(matches(0x10_0000), 1);
    assert_eq!(matches(0x10_0ff8), 1, "a pointer still fits");
    assert_eq!(matches(0x10_0ff9), 0, "a pointer would cross the end");
    assert_eq!(matches(0x20_0000), 0, "not executable");
    title.put(info + 416, &1u32.to_le_bytes());
    segment(1, 0x20_0000, 0x1000, 5);
    assert_eq!(matches(0x20_0000), 0, "past the count");
    title.put(0x1300, &[0xff; 16]);
    assert_eq!(title.call(KERNEL, "-YTW+qXc3CQ", &[0x1300]), 0);
    assert_eq!(
        title.get::<16>(0x1300),
        [0; 16],
        "libkernel has no guest text"
    );
    assert_eq!(title.call(KERNEL, "kbw4UHHSYy0", &[info]), 0);
}

#[test]
fn rusage_signals_and_stack_addresses() {
    let title = Title::new();
    let rusage = |who: i32| title.call(KERNEL, "hHlZQUnlxSM", &[who as u32 as u64, 0x1100]);
    // Windows updates a process's CPU time about every 15.6 ms, so a short burn can read as
    // zero: spin for a fixed 40 ms of wall time, which always spans a tick.
    let start = std::time::Instant::now();
    let mut burn = 0u64;
    while start.elapsed() < Duration::from_millis(40) {
        burn = (0..10_000u64).fold(burn, |sum, value| sum.wrapping_add(value * value));
    }
    assert_ne!(burn, 1);
    assert_eq!(rusage(0), 0);
    let user =
        u64::from_le_bytes(title.get(0x1100)) * 1_000_000 + u64::from_le_bytes(title.get(0x1108));
    assert!(
        user > 0 || u64::from_le_bytes(title.get(0x1118)) > 0,
        "process CPU time"
    );
    title.put(0x1100, &[0xff; 144]);
    assert_eq!(rusage(-1), 0);
    assert_eq!(title.get::<144>(0x1100), [0; 144], "no children");
    assert_eq!(rusage(2), u64::MAX);
    assert_eq!(errno(&title), 22);
    assert_eq!(title.call(KERNEL, "hHlZQUnlxSM", &[0, 0]), u64::MAX);
    assert_eq!(errno(&title), 14);

    let signal = |number, handler| title.call(KERNEL, "VADc3MNQ3cM", &[number, handler]);
    assert_eq!(signal(2, 0x4000), 0, "SIG_DFL first");
    assert_eq!(signal(2, 0x5000), 0x4000);
    assert_eq!(signal(9, 0x5000), u64::MAX, "SIGKILL");
    assert_eq!(signal(129, 0x5000), u64::MAX);

    assert_eq!(title.call(KERNEL, "nsYoNRywwNg", &[0x1300]), 0);
    let attribute = u64::from_le_bytes(title.get(0x1300));
    title.put(0x1310, &[0xff; 8]);
    assert_eq!(title.call(KERNEL, "Ru36fiTtJzA", &[0x1300, 0x1310]), 0);
    assert_eq!(title.get::<8>(0x1310), [0; 8]);
    assert_ne!(attribute, 0);
}

#[test]
fn chmod_and_utimes_change_a_writable_file() {
    let root = std::env::temp_dir().join(format!("psxrs-chmod-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("save/dir")).expect("folders");
    let file = root.join("save/data.bin");
    std::fs::write(&file, b"data").expect("file");
    let vfs = os::Vfs::new(root.clone());
    let store = Arc::new(os::HostStore::new(root.join("save")));
    assert!(vfs.add_mount("/savedata0", store).expect("mount"));
    let mut title = Title::new();
    os::register_files(&mut title.registry, vfs).expect("files");
    let call = |nid, path: &str, value| {
        title.put(0x1200, &[0; 0x100]);
        title.put(0x1200, path.as_bytes());
        title.call(KERNEL, nid, &[0x1200, value])
    };
    let (chmod, utimes) = ("fgIsQ10xYVA", "0Cq8ipKr9n0");
    assert_eq!(call(chmod, "/savedata0/data.bin", 0o444), 0);
    assert!(
        std::fs::metadata(&file)
            .expect("meta")
            .permissions()
            .readonly()
    );
    assert_eq!(call(chmod, "/savedata0/data.bin", 0o644), 0);
    assert!(
        !std::fs::metadata(&file)
            .expect("meta")
            .permissions()
            .readonly()
    );
    assert_eq!(call(chmod, "/savedata0/none.bin", 0o644), 0x8002_0002);
    assert_eq!(call(chmod, "/app0/save/data.bin", 0o644), 0x8002_001e);
    let mut times = Vec::new();
    for seconds in [1_000_000_000u64, 1_500_000_000] {
        times.extend(seconds.to_le_bytes());
        times.extend(250_000u64.to_le_bytes());
    }
    title.put(0x1300, &times);
    assert_eq!(call(utimes, "/savedata0/data.bin", 0x1300), 0);
    let modified = std::fs::metadata(&file)
        .expect("meta")
        .modified()
        .expect("time");
    let expected = UNIX_EPOCH + Duration::from_secs(1_500_000_000) + Duration::from_millis(250);
    assert_eq!(modified, expected);
    title.put(0x1308, &1_000_000u64.to_le_bytes());
    assert_eq!(call(utimes, "/savedata0/data.bin", 0x1300), 0x8002_0016);
    assert_eq!(title.call(KERNEL, utimes, &[0, 0]), 0x8002_000e);
    std::fs::remove_dir_all(&root).expect("remove");
}
