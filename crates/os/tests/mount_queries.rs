#![allow(clippy::expect_used)]

//! Mounts under the file calls: a patch layer over an application layer (the upper file wins,
//! the lower shows through, directories join), in-memory metadata files, and the guest file
//! calls reading through a layered `/app0` exactly as through a folder.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use os::{FileSource, HostMount, LayeredMount, Mount, Node, Vfs};
use support::{fixture_memory, fixture_registry, query};

const OPEN: &str = "1G3lF1Gg1k8";
const READ: &str = "Cg4srZ6TKbU";
const PREAD: &str = "+r3rMFwItV4";
const SEEK: &str = "oib76F-12fk";
const FSTAT: &str = "kBwCPsYX-m4";
const STAT: &str = "eV9wAD2riIA";
const NOT_FOUND: u64 = 0x8002_0002;
const PATH: u64 = 0x1000;
const BUFFER: u64 = 0x1100;
const STATS: u64 = 0x1200;

/// Two folders standing for a patch (`eboot.bin`, `patch/new.bin`) and its application
/// (`eboot.bin`, `sce_module/libc.prx`, `patch/old.bin`).
fn layers(test: &str) -> (PathBuf, Vfs) {
    let root = std::env::temp_dir().join(format!("psxrs-mount-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, bytes) in [
        ("upper/eboot.bin", &b"patched eboot"[..]),
        ("upper/patch/new.bin", b"new"),
        ("lower/eboot.bin", b"base"),
        ("lower/sce_module/libc.prx", b"0123456789"),
        ("lower/patch/old.bin", b"old"),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, bytes).expect("file");
    }
    let stack: Vec<Arc<dyn Mount>> = vec![
        Arc::new(HostMount::new(root.join("upper"))),
        Arc::new(HostMount::new(root.join("lower"))),
    ];
    (root, Vfs::mounted(Arc::new(LayeredMount::new(stack))))
}

fn size(vfs: &Vfs, path: &str) -> Option<u64> {
    match vfs.node(path).expect("node") {
        Some(Node::File { size, .. }) => Some(size),
        _ => None,
    }
}

fn contents(vfs: &Vfs, path: &str) -> Vec<u8> {
    let mut file = vfs.open(path).expect("open").expect("a file");
    let mut bytes = vec![0u8; file.size().expect("size") as usize];
    assert_eq!(file.read_at(0, &mut bytes), Ok(bytes.len()));
    bytes
}

#[test]
fn the_upper_layer_wins_and_the_lower_shows_through() {
    let (root, vfs) = layers("layers");
    assert_eq!(contents(&vfs, "/app0/eboot.bin"), b"patched eboot");
    assert_eq!(size(&vfs, "/app0/eboot.bin"), Some(13));
    assert_eq!(contents(&vfs, "/app0/sce_module/libc.prx"), b"0123456789");
    assert_eq!(contents(&vfs, "/app0/patch/new.bin"), b"new");
    assert_eq!(contents(&vfs, "/app0/patch/old.bin"), b"old");
    for folder in ["/app0", "/app0/", "/app0/patch", "/app0/sce_module"] {
        assert!(
            matches!(vfs.node(folder), Ok(Some(Node::Directory { .. }))),
            "{folder}"
        );
        assert!(vfs.open(folder).expect("open").is_none(), "{folder}");
    }
    assert_eq!(vfs.node("/app0/missing.bin"), Ok(None));
    assert!(vfs.open("/app0/missing.bin").expect("open").is_none());
    // `.` and empty names name the same folder (GTA VI opens `/app0/./data/...`)
    assert_eq!(contents(&vfs, "/app0/./eboot.bin"), b"patched eboot");
    assert_eq!(
        contents(&vfs, "/app0//sce_module/./libc.prx"),
        b"0123456789"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn paths_outside_the_mounts_or_leaving_them_are_refused() {
    let (root, vfs) = layers("refused");
    let refused = |path: &str| vfs.node(path).expect_err(path).to_string();
    assert!(refused("/app0/../lower/eboot.bin").contains("traversal"));
    assert!(refused("/app0x/eboot.bin").contains("not configured"));
    assert!(refused("/data/save.bin").contains("not configured"));
    assert!(
        vfs.host_path("/app0/eboot.bin")
            .expect_err("no host folder")
            .to_string()
            .contains("not a host folder")
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn positioned_reads_are_short_only_at_the_end() {
    let mut bytes: Vec<u8> = b"0123456789".to_vec();
    let mut out = [0u8; 4];
    assert_eq!(FileSource::size(&bytes), Ok(10));
    assert_eq!(bytes.read_at(8, &mut out), Ok(2));
    assert_eq!(&out[..2], b"89");
    assert_eq!(bytes.read_at(10, &mut out), Ok(0));
    assert_eq!(bytes.read_at(99, &mut out), Ok(0));
    let (root, vfs) = layers("positioned");
    let mut file = vfs
        .open("/app0/sce_module/libc.prx")
        .expect("open")
        .expect("file");
    assert_eq!(file.read_at(7, &mut out), Ok(3));
    assert_eq!(&out[..3], b"789");
    assert_eq!(file.read_at(2, &mut out), Ok(4));
    assert_eq!(&out, b"2345");
    assert_eq!(file.read_at(10, &mut out), Ok(0));
    let _ = std::fs::remove_dir_all(root);
}

fn put(memory: &Mutex<Vec<u8>>, at: u64, bytes: &[u8]) {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + bytes.len()].copy_from_slice(bytes);
}

fn get(memory: &Mutex<Vec<u8>>, at: u64, length: usize) -> Vec<u8> {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + length].to_vec()
}

/// The guest calls over a layered `/app0`: the descriptor keeps its own offset, pread leaves it,
/// seeks from the end use the served file's size, stat reports the upper file.
#[test]
fn the_file_calls_read_through_layers() {
    let (root, vfs) = layers("calls");
    let mut registry = fixture_registry();
    os::register_files(&mut registry, vfs).expect("files");
    let memory = fixture_memory(0x300);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    put(&memory, PATH, b"/app0/sce_module/libc.prx\0");
    let fd = call(OPEN, vec![PATH, 0, 0]);
    assert_eq!(fd, 3);
    assert_eq!(call(READ, vec![fd, BUFFER, 4]), 4);
    assert_eq!(get(&memory, BUFFER, 4), b"0123");
    assert_eq!(call(PREAD, vec![fd, BUFFER, 3, 7]), 3);
    assert_eq!(get(&memory, BUFFER, 3), b"789");
    assert_eq!(call(SEEK, vec![fd, 0, 1]), 4);
    assert_eq!(call(SEEK, vec![fd, (-2i64) as u64, 2]), 8);
    assert_eq!(call(READ, vec![fd, BUFFER, 100]), 2);
    assert_eq!(get(&memory, BUFFER, 2), b"89");
    assert_eq!(call(READ, vec![fd, BUFFER, 100]), 0);
    assert_eq!(call(FSTAT, vec![fd, STATS]), 0);
    assert_eq!(get(&memory, STATS, 120)[72], 10);
    put(&memory, PATH, b"/app0/eboot.bin\0");
    assert_eq!(call(STAT, vec![PATH, STATS]), 0);
    assert_eq!(get(&memory, STATS, 120)[72], 13);
    let second = call(OPEN, vec![PATH, 0, 0]);
    assert_eq!(second, 4);
    assert_eq!(call(READ, vec![second, BUFFER, 7]), 7);
    assert_eq!(get(&memory, BUFFER, 7), b"patched");
    put(&memory, PATH, b"/app0/patch/gone.bin\0");
    assert_eq!(call(OPEN, vec![PATH, 0, 0]), NOT_FOUND);
    assert_eq!(call(STAT, vec![PATH, STATS]), NOT_FOUND);
    let _ = std::fs::remove_dir_all(root);
}
