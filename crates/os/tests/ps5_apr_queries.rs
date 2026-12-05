#![allow(clippy::expect_used)]

//! The APR file ids: resolving paths (with a prefix, plain and `ForEach`), ids that stay the same
//! for a path, the directory size, the errors, and a file's stat and size by id.

#[path = "support/title.rs"]
mod title;

use title::Title;

const KERNEL: &str = "libkernel";
const PREFIX_SIZES: &str = "w5fcCG+t31g";
const PREFIX_SIZES_EACH: &str = "C+Khtbbx2g8";
const IDS: &str = "WT-5NKy42fw";
const STAT: &str = "ApkYaHb8Sek";
const SIZE: &str = "WvEu7yl3Ivg";
const MINUS_ONE: u64 = u64::MAX;
const ERRNO: u64 = 0x1030;
const PREFIX: u64 = 0x1100;
const PATHS: [u64; 3] = [0x1140, 0x1160, 0x1180];
const LIST: u64 = 0x1200;
const IDS_OUT: u64 = 0x1240;
const SIZES_OUT: u64 = 0x1260;
const RESULTS: u64 = 0x1280;
const ERROR_INDEX: u64 = 0x12a0;
const STAT_OUT: u64 = 0x1300;

/// `/app0` with `pack/a.rpf` (10 bytes) and a directory `pack/dir`; the paths `a.rpf`, `dir` and
/// `none` behind the prefix `/app0/pack/`.
fn title(test: &str) -> Title {
    let root = std::env::temp_dir().join(format!("psxrs-apr-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("pack/dir")).expect("app0");
    std::fs::write(root.join("pack/a.rpf"), b"0123456789").expect("file");
    let mut title = Title::new();
    os::register_files(&mut title.registry, os::Vfs::new(root)).expect("files");
    title.put(PREFIX, b"/app0/pack/\0");
    for (at, name) in PATHS.iter().zip([&b"a.rpf\0"[..], b"dir\0", b"none\0"]) {
        title.put(*at, name);
    }
    for (index, at) in PATHS.iter().enumerate() {
        title.put(LIST + index as u64 * 8, &at.to_le_bytes());
    }
    title
}

fn u32_at(title: &Title, at: u64) -> u32 {
    u32::from_le_bytes(title.get(at))
}

fn u64_at(title: &Title, at: u64) -> u64 {
    u64::from_le_bytes(title.get(at))
}

#[test]
fn ids_and_sizes_with_a_prefix() {
    let title = title("prefix");
    let call = |count| {
        let args = [PREFIX, LIST, count, IDS_OUT, SIZES_OUT, ERROR_INDEX];
        title.call(KERNEL, PREFIX_SIZES, &args)
    };
    assert_eq!(call(2), 0);
    assert_eq!(
        (u32_at(&title, IDS_OUT), u32_at(&title, IDS_OUT + 4)),
        (1, 2)
    );
    assert_eq!(u64_at(&title, SIZES_OUT), 10);
    assert_eq!(
        u64_at(&title, SIZES_OUT + 8),
        0x1_0000,
        "a directory resolves as 64 KiB"
    );
    // the same paths keep their ids; the missing third stops the call
    assert_eq!(call(3), MINUS_ONE);
    assert_eq!(u32_at(&title, ERRNO), 2);
    assert_eq!(u32_at(&title, ERROR_INDEX), 2);
    assert_eq!(u32_at(&title, IDS_OUT + 8), u32::MAX);
    assert_eq!(
        (u32_at(&title, IDS_OUT), u32_at(&title, IDS_OUT + 4)),
        (1, 2)
    );
}

#[test]
fn for_each_reports_every_path_and_counts_the_resolved() {
    let title = title("each");
    let args = [PREFIX, LIST, 3, IDS_OUT, SIZES_OUT, RESULTS];
    assert_eq!(title.call(KERNEL, PREFIX_SIZES_EACH, &args), 2);
    let results: Vec<u32> = (0..3).map(|i| u32_at(&title, RESULTS + i * 4)).collect();
    assert_eq!(results, [0, 0, 0x8002_0002]);
    assert_eq!(u32_at(&title, IDS_OUT + 8), u32::MAX);
}

#[test]
fn bad_calls_are_einval_and_stat_and_size_read_by_id() {
    let title = title("stat");
    assert_eq!(title.call(KERNEL, IDS, &[0, 1, IDS_OUT, 0]), MINUS_ONE);
    assert_eq!(u32_at(&title, ERRNO), 22);
    assert_eq!(title.call(KERNEL, IDS, &[LIST, 0, IDS_OUT, 0]), MINUS_ONE);
    assert_eq!(title.call(KERNEL, IDS, &[LIST, 1, 0, 0]), MINUS_ONE);
    let args = [PREFIX, LIST, 2, IDS_OUT, SIZES_OUT, 0];
    assert_eq!(title.call(KERNEL, PREFIX_SIZES, &args), 0);
    assert_eq!(title.call(KERNEL, STAT, &[1, STAT_OUT]), 0);
    let stat: [u8; 120] = title.get(STAT_OUT);
    assert_eq!(u16::from_le_bytes([stat[8], stat[9]]), 0o100_777);
    assert_eq!(
        u64::from_le_bytes(stat[72..80].try_into().expect("size")),
        10
    );
    assert_eq!(title.call(KERNEL, STAT, &[2, STAT_OUT]), 0);
    let stat: [u8; 120] = title.get(STAT_OUT);
    assert_eq!(u16::from_le_bytes([stat[8], stat[9]]), 0o040_777);
    assert_eq!(
        u64::from_le_bytes(stat[72..80].try_into().expect("size")),
        0
    );
    assert_eq!(title.call(KERNEL, SIZE, &[1, SIZES_OUT]), 0);
    assert_eq!(u64_at(&title, SIZES_OUT), 10);
    assert_eq!(title.call(KERNEL, SIZE, &[9, SIZES_OUT]), MINUS_ONE);
    assert_eq!(u32_at(&title, ERRNO), 2);
}
