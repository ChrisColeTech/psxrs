#![allow(clippy::expect_used)]

mod support;

use std::path::PathBuf;
use std::sync::Mutex;

use support::{fixture_memory, fixture_registry, query};

const OPEN: &str = "1G3lF1Gg1k8";
const CLOSE: &str = "UK2Tl2DWUns";
const READ: &str = "Cg4srZ6TKbU";
const PREAD: &str = "+r3rMFwItV4";
const SEEK: &str = "oib76F-12fk";
const FSTAT: &str = "kBwCPsYX-m4";
const STAT: &str = "eV9wAD2riIA";
const REACHABLE: &str = "uWyW3v98sU4";
const NAME_TOO_LONG: u64 = 0x8002_003f;
const NOT_FOUND: u64 = 0x8002_0002;
const BAD_DESCRIPTOR: u64 = 0x8002_0009;
const READ_ONLY: u64 = 0x8002_001e;
const IS_DIRECTORY: u64 = 0x8002_0015;
const INVALID: u64 = 0x8002_0016;
const PATH: u64 = 0x1000;
const BUFFER: u64 = 0x1100;
const STATS: u64 = 0x1200;

/// A fresh `/app0` holding `data.bin` ("0123456789") and a directory `dir`.
fn app0(test: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-files-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dir")).expect("app0");
    std::fs::write(root.join("data.bin"), b"0123456789").expect("file");
    root
}

fn registry(root: PathBuf) -> os::Registry {
    let mut registry = fixture_registry();
    os::register_files(&mut registry, os::Vfs::new(root)).expect("files");
    registry
}

fn put(memory: &Mutex<Vec<u8>>, at: u64, bytes: &[u8]) {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + bytes.len()].copy_from_slice(bytes);
}

fn get(memory: &Mutex<Vec<u8>>, at: u64, length: usize) -> Vec<u8> {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + length].to_vec()
}

/// Open, read, pread (position kept), seek, fstat and close one `/app0` file.
#[test]
fn an_app0_file_reads_seeks_and_closes() {
    let root = app0("read");
    let registry = registry(root.clone());
    let memory = fixture_memory(0x300);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    put(&memory, PATH, b"/app0/data.bin\0");
    let fd = call(OPEN, vec![PATH, 0, 0]);
    assert_eq!(fd, 3);
    assert_eq!(call(READ, vec![fd, BUFFER, 4]), 4);
    assert_eq!(get(&memory, BUFFER, 4), b"0123");
    assert_eq!(call(PREAD, vec![fd, BUFFER, 3, 7]), 3);
    assert_eq!(get(&memory, BUFFER, 3), b"789");
    assert_eq!(call(READ, vec![fd, BUFFER, 100]), 6);
    assert_eq!(get(&memory, BUFFER, 6), b"456789");
    assert_eq!(call(SEEK, vec![fd, (-2i64) as u64, 2]), 8);
    assert_eq!(call(SEEK, vec![fd, (-9i64) as u64, 1]), INVALID);
    assert_eq!(call(FSTAT, vec![fd, STATS]), 0);
    let stat = get(&memory, STATS, 120);
    assert_eq!(u16::from_le_bytes([stat[8], stat[9]]), 0o100_777);
    assert_eq!(stat[72], 10);
    assert_eq!(call(CLOSE, vec![fd]), 0);
    assert_eq!(call(CLOSE, vec![fd]), BAD_DESCRIPTOR);
    assert_eq!(call(READ, vec![fd, BUFFER, 1]), BAD_DESCRIPTOR);
    let _ = std::fs::remove_dir_all(root);
}

/// Missing files are ENOENT, writes to `/app0` EROFS, a directory opened for writing EISDIR,
/// and `stat` reports a directory.
#[test]
fn app0_refuses_writes_and_reports_missing_files() {
    let root = app0("refuse");
    let registry = registry(root.clone());
    let memory = fixture_memory(0x300);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    put(&memory, PATH, b"/app0/missing.pgm\0");
    assert_eq!(call(OPEN, vec![PATH, 0, 0]), NOT_FOUND);
    assert_eq!(call(OPEN, vec![PATH, 0x201, 0o666]), READ_ONLY);
    assert_eq!(call(STAT, vec![PATH, STATS]), NOT_FOUND);
    put(&memory, PATH, b"/app0/data.bin\0");
    assert_eq!(call(OPEN, vec![PATH, 1, 0]), READ_ONLY);
    assert_eq!(call(OPEN, vec![PATH, 3, 0]), INVALID);
    put(&memory, PATH, b"/app0/dir\0");
    assert_eq!(call(OPEN, vec![PATH, 2, 0]), IS_DIRECTORY);
    assert_eq!(call(OPEN, vec![PATH, 0, 0]), 3);
    assert_eq!(call(STAT, vec![PATH, STATS]), 0);
    let stat = get(&memory, STATS, 120);
    assert_eq!(u16::from_le_bytes([stat[8], stat[9]]), 0o040_777);
    let _ = std::fs::remove_dir_all(root);
}

/// A relative path is the working directory's, `/app0`; a name no host file can have (GTA VI
/// stats `memory:$...`) is missing, even beside a host file whose NTFS stream it would name.
#[test]
fn a_relative_path_is_app0s_and_a_colon_name_is_missing() {
    let root = app0("relative");
    std::fs::write(root.join("memory"), b"x").expect("a file the stream would belong to");
    let registry = registry(root.clone());
    let memory = fixture_memory(0x300);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    put(&memory, PATH, b"data.bin\0");
    assert_eq!(call(STAT, vec![PATH, STATS]), 0);
    assert_eq!(call(OPEN, vec![PATH, 0, 0]), 3);
    put(
        &memory,
        PATH,
        b"memory:$80614800000,926563,0:str:00004(1063799)\0",
    );
    assert_eq!(call(STAT, vec![PATH, STATS]), NOT_FOUND);
    assert_eq!(call(OPEN, vec![PATH, 0, 0]), NOT_FOUND);
    put(&memory, PATH, b"/app0/memory::$DATA\0");
    assert_eq!(call(STAT, vec![PATH, STATS]), NOT_FOUND);
    let _ = std::fs::remove_dir_all(root);
}

/// `sceKernelCheckReachability` answers 0 for a file or a directory that is there, and the
/// error for a path that is missing, empty, null or longer than 255 bytes.
#[test]
fn reachability_is_whether_the_path_exists() {
    let root = app0("reach");
    let registry = registry(root.clone());
    let memory = fixture_memory(0x300);
    let reach = |path: &[u8]| {
        put(&memory, PATH, path);
        query(&registry, "libkernel", REACHABLE, vec![PATH], &memory)
    };
    assert_eq!(reach(b"/app0/data.bin\0"), 0);
    assert_eq!(reach(b"/app0/dir\0"), 0);
    assert_eq!(reach(b"/app0/missing.bin\0"), NOT_FOUND);
    assert_eq!(reach(b"\0"), NOT_FOUND);
    let path_of = |length: usize| {
        let mut path = b"/app0/".to_vec();
        path.resize(length, b'a');
        path.push(0);
        path
    };
    assert_eq!(reach(&path_of(255)), NOT_FOUND);
    assert_eq!(reach(&path_of(256)), NAME_TOO_LONG);
    let null = query(&registry, "libkernel", REACHABLE, vec![0], &memory);
    assert_eq!(null, INVALID);
    let _ = std::fs::remove_dir_all(root);
}
