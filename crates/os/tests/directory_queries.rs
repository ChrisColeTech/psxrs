//! `sceKernelGetdirentries` and `sceKernelGetdents`: an open directory read as records, over a
//! host folder and over a patch layered on its application.
#![allow(clippy::expect_used)]

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use os::{HostMount, LayeredMount, Mount, Vfs};
use support::{fixture_memory, fixture_registry, query};

const OPEN: &str = "1G3lF1Gg1k8";
const CLOSE: &str = "UK2Tl2DWUns";
const ENTRIES: &str = "taRWhTJFTgE";
const DENTS: &str = "j2AIqSqJP0w";
const BAD_DESCRIPTOR: u64 = 0x8002_0009;
const INVALID: u64 = 0x8002_0016;
const PATH: u64 = 0x1000;
const BASE: u64 = 0x1100;
const BUFFER: u64 = 0x1200;

fn folder(test: &str, files: &[&str]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-dir-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(path, b"x").expect("file");
    }
    root
}

fn put(memory: &Mutex<Vec<u8>>, at: u64, bytes: &[u8]) {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + bytes.len()].copy_from_slice(bytes);
}

/// The records in `length` bytes at `BUFFER`: (file number, type, name).
fn records(memory: &Mutex<Vec<u8>>, length: usize) -> Vec<(u32, u8, String)> {
    let memory = memory.lock().expect("memory");
    let bytes = &memory[(BUFFER - 0x1000) as usize..][..length];
    let (mut at, mut found) = (0, Vec::new());
    while at < length {
        let number = u32::from_le_bytes(bytes[at..at + 4].try_into().expect("number"));
        let record = usize::from(u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]));
        let name = &bytes[at + 8..at + 8 + usize::from(bytes[at + 7])];
        assert_eq!(bytes[at + 8 + name.len()], 0, "the name is terminated");
        assert_eq!(record % 4, 0, "records are padded to four bytes");
        found.push((
            number,
            bytes[at + 6],
            String::from_utf8_lossy(name).into_owned(),
        ));
        at += record;
    }
    assert_eq!(at, length, "the last record runs to the end");
    found
}

fn named(number: u32, kind: u8, name: &str) -> (u32, u8, String) {
    (number, kind, name.to_owned())
}

#[test]
fn a_host_directory_reads_as_records_until_its_end() {
    let root = folder("host", &["b.bin", "a.bin", "sub/inner.bin"]);
    let mut registry = fixture_registry();
    os::register_files(&mut registry, Vfs::new(root)).expect("files");
    let memory = fixture_memory(0x1000);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    put(&memory, PATH, b"/app0\0");
    let directory = call(OPEN, vec![PATH, 0x2_0000, 0]);
    assert_eq!(directory, 3);
    assert_eq!(call(ENTRIES, vec![9, BUFFER, 0x400, BASE]), BAD_DESCRIPTOR);
    assert_eq!(call(ENTRIES, vec![directory, BUFFER, 511, BASE]), INVALID);
    put(&memory, BASE, &[0xff; 8]);
    assert_eq!(call(ENTRIES, vec![directory, BUFFER, 0x400, BASE]), 0x200);
    assert_eq!(
        memory.lock().expect("memory")[0x100..0x108],
        [0; 8],
        "read from 0"
    );
    let expected = [
        named(1, 8, "a.bin"),
        named(2, 8, "b.bin"),
        named(3, 4, "sub"),
    ];
    assert_eq!(records(&memory, 0x200), expected);
    assert_eq!(
        call(ENTRIES, vec![directory, BUFFER, 0x400, BASE]),
        0,
        "the end"
    );
    let base = memory.lock().expect("memory")[0x100..0x108].to_vec();
    assert_eq!(base, 0x200u64.to_le_bytes(), "the position before the read");
    assert_eq!(call(CLOSE, vec![directory]), 0);

    // a second open reads from the start; without a base pointer; a file is not a directory
    put(&memory, PATH, b"/app0/sub\0");
    let inner = call(OPEN, vec![PATH, 0, 0]);
    assert_eq!(call(DENTS, vec![inner, BUFFER, 0x200]), 0x200);
    assert_eq!(records(&memory, 0x200), [named(1, 8, "inner.bin")]);
    put(&memory, PATH, b"/app0/a.bin\0");
    let file = call(OPEN, vec![PATH, 0, 0]);
    assert_eq!(call(DENTS, vec![file, BUFFER, 0x200]), INVALID);
}

/// `/data` served by a writable mount: a file is created and written on the host, a folder
/// is made, and the directory lists both. Without the mount the write still stops by name.
#[test]
fn a_title_writes_to_its_data_mount_and_lists_it() {
    let (root, data) = (folder("app0", &["eboot.bin"]), folder("data", &["old.bin"]));
    let vfs = Vfs::new(root);
    let mut registry = fixture_registry();
    os::register_files(&mut registry, vfs.clone()).expect("files");
    let memory = fixture_memory(0x1000);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    put(&memory, PATH, b"/data/new.bin\0");
    let args = support::QueryArgs {
        integers: vec![PATH, 0x201, 0o666],
        memory: Arc::clone(&memory),
    };
    let unserved = registry.call(os::Call {
        backend: os::Backend::Native,
        thread: 1,
        module: "libkernel",
        nid: OPEN,
        caller: 0,
        args: &args,
    });
    assert!(unserved.is_err(), "no /data mount yet");

    let store = Arc::new(os::HostStore::new(data.clone()));
    assert_eq!(vfs.add_mount("/data", store), Ok(true));
    let file = call(OPEN, vec![PATH, 0x201, 0o666]);
    assert_eq!(file, 3, "created for writing");
    put(&memory, BUFFER, b"kept");
    assert_eq!(call("4wSze92BhLI", vec![file, BUFFER, 4]), 4);
    assert_eq!(call(CLOSE, vec![file]), 0);
    assert_eq!(
        std::fs::read(data.join("new.bin")).expect("host file"),
        b"kept"
    );
    put(&memory, PATH, b"/data/made\0");
    assert_eq!(call("1-LFLmRFxxM", vec![PATH, 0o777]), 0);
    put(&memory, PATH, b"/data\0");
    let directory = call(OPEN, vec![PATH, 0x2_0000, 0]);
    assert_eq!(call(DENTS, vec![directory, BUFFER, 0x200]), 0x200);
    let expected = [
        named(1, 4, "made"),
        named(2, 8, "new.bin"),
        named(3, 8, "old.bin"),
    ];
    assert_eq!(records(&memory, 0x200), expected);
}

#[test]
fn a_patch_over_its_application_lists_both() {
    let patch = folder("patch", &["eboot.bin", "data/new.bin", "shared"]);
    let base = folder(
        "base",
        &["eboot.bin", "data/old.bin", "shared/was-a-folder"],
    );
    let layers: Vec<Arc<dyn Mount>> = vec![
        Arc::new(HostMount::new(patch)),
        Arc::new(HostMount::new(base)),
    ];
    let mount = LayeredMount::new(layers);
    let listed = |path: &str| mount.list(path).expect("list");
    let entry = |name: &str, directory: bool| (name.to_owned(), directory);
    let root = [
        entry("data", true),
        entry("eboot.bin", false),
        entry("shared", false),
    ];
    assert_eq!(
        listed(""),
        Some(root.to_vec()),
        "the patch's file hides the folder"
    );
    let data = [entry("new.bin", false), entry("old.bin", false)];
    assert_eq!(listed("data"), Some(data.to_vec()));
    assert_eq!(listed("eboot.bin"), None);
    assert_eq!(listed("missing"), None);
}
