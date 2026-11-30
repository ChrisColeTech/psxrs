#![allow(clippy::expect_used)]

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query};

const INITIALIZE: &str = "ts6GlZOKRrE";
const TERMINATE: &str = "MPe0EeBGM-E";
const OPEN: &str = "M1Gma1ocrGE";
const CLOSE: &str = "Uco1I0dlDi8";
const CHUNK_ID: &str = "73fF1MFU8hA";
const LOCUS: &str = "uWIYLFkkwqk";
const PROGRESS: &str = "-RJWNMK3fC8";
const LANGUAGE: &str = "3OMbYZBaa50";
const SET_LANGUAGE: &str = "LosLlHOpNqQ";
const SPEED: &str = "rvBSfTimejE";
const SET_SPEED: &str = "4AAcTU9R3XM";
const ETA: &str = "v6EZ-YWRdMs";
const TODO: &str = "Nn7zKwnA5q0";
const PREFETCH: &str = "-Q1-u1a7p0g";
const INVALID: u64 = 0x80b2_0004;
const NOT_INITIALIZED: u64 = 0x80b2_0005;
const ALREADY: u64 = 0x80b2_0006;
const BAD_HANDLE: u64 = 0x80b2_0009;
const BAD_POINTER: u64 = 0x80b2_000a;
const BAD_SIZE: u64 = 0x80b2_000b;
const BAD_CHUNK: u64 = 0x80b2_000c;
const NOT_SUPPORTED: u64 = 0x80b2_000e;
const BAD_LOCUS: u64 = 0x80b2_0010;
// Guest layout: init params, handle, chunk ids, loci, progress, id list, entries, scratch.
const PARAMS: u64 = 0x1000;
const HANDLE: u64 = 0x1010;
const IDS: u64 = 0x1020;
const LOCI: u64 = 0x1030;
const OUT: u64 = 0x1040;
const LIST: u64 = 0x1060;
const ENTRIES: u64 = 0x1070;
const SCRATCH: u64 = 0x1080;

/// Two chunks: chunk 0 holds mchunk 0 (0x1000 bytes), chunk 1 holds mchunk 1 (0x2000 bytes).
fn chunk_file() -> Vec<u8> {
    let mut data = vec![0u8; 0x1a0];
    data[..4].copy_from_slice(b"plgo");
    data[0x0a] = 2;
    data[0x0c] = 2;
    data[0x10..0x14].copy_from_slice(&0x1a0u32.to_le_bytes());
    let tables = [(0x100u32, 0x40u32), (0x140, 4), (0x150, 6), (0x160, 0x20)];
    for (index, (offset, length)) in tables.into_iter().enumerate() {
        data[0xc0 + index * 8..0xc4 + index * 8].copy_from_slice(&offset.to_le_bytes());
        data[0xc4 + index * 8..0xc8 + index * 8].copy_from_slice(&length.to_le_bytes());
    }
    for chunk in 0..2usize {
        let at = 0x100 + chunk * 32;
        data[at + 14] = 1;
        data[at + 24..at + 28].copy_from_slice(&(chunk as u32 * 2).to_le_bytes());
        data[at + 28..at + 32].copy_from_slice(&(chunk as u32 * 2).to_le_bytes());
        data[0x140 + chunk * 2] = chunk as u8;
        let size = 0x1000u64 << chunk;
        data[0x168 + chunk * 16..0x170 + chunk * 16].copy_from_slice(&size.to_le_bytes());
    }
    data[0x150..0x154].copy_from_slice(b"a\0b\0");
    data
}

fn app0(name: &str, file: Option<&[u8]>) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-playgo-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sce_sys")).expect("sce_sys");
    if let Some(bytes) = file {
        std::fs::write(root.join("sce_sys/playgo-chunk.dat"), bytes).expect("file");
    }
    root
}

fn setup(name: &str, file: Option<&[u8]>) -> (os::Registry, Arc<Mutex<Vec<u8>>>, PathBuf) {
    let root = app0(name, file);
    let mut registry = fixture_registry();
    os::register_playgo(&mut registry, os::Vfs::new(root.clone()), 1).expect("playgo");
    let memory = fixture_memory(0x100);
    let mut bytes = memory.lock().expect("memory");
    bytes[0..8].copy_from_slice(&0x5000u64.to_le_bytes());
    bytes[8..12].copy_from_slice(&0x20_0000u32.to_le_bytes());
    bytes[0x20..0x26].copy_from_slice(&[0, 0, 1, 0, 2, 0]);
    drop(bytes);
    (registry, memory, root)
}

fn read(memory: &Mutex<Vec<u8>>, at: u64, len: usize) -> Vec<u8> {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + len].to_vec()
}

fn u64_at(memory: &Mutex<Vec<u8>>, at: u64) -> u64 {
    u64::from_le_bytes(read(memory, at, 8).try_into().expect("u64"))
}

#[test]
fn the_chunk_table_answers_ids_loci_and_progress() {
    let (registry, memory, root) = setup("table", Some(&chunk_file()));
    let call = |nid, args| query(&registry, "libScePlayGo", nid, args, &memory);
    assert_eq!(call(OPEN, vec![HANDLE, 0]), NOT_INITIALIZED);
    assert_eq!(call(INITIALIZE, vec![PARAMS]), 0);
    assert_eq!(call(INITIALIZE, vec![PARAMS]), ALREADY);
    assert_eq!(call(OPEN, vec![HANDLE, 0]), 0);
    assert_eq!(read(&memory, HANDLE, 4), [1, 0, 0, 0]);
    assert_eq!(call(CHUNK_ID, vec![1, 0, 0, ENTRIES]), 0);
    assert_eq!(read(&memory, ENTRIES, 4), [2, 0, 0, 0]);
    assert_eq!(call(CHUNK_ID, vec![1, LIST, 1, ENTRIES]), 0);
    assert_eq!(read(&memory, LIST, 4), [0, 0, 0, 0]);
    assert_eq!(read(&memory, ENTRIES, 4), [1, 0, 0, 0]);
    assert_eq!(call(CHUNK_ID, vec![1, LIST, 8, ENTRIES]), 0);
    assert_eq!(read(&memory, LIST, 4), [0, 0, 1, 0]);
    assert_eq!(call(LOCUS, vec![1, IDS, 2, LOCI]), 0);
    assert_eq!(read(&memory, LOCI, 2), [3, 3]);
    assert_eq!(call(LOCUS, vec![1, IDS, 3, LOCI]), BAD_CHUNK);
    assert_eq!(read(&memory, LOCI, 3), [3, 3, 0]);
    assert_eq!(call(PROGRESS, vec![1, IDS, 2, OUT]), 0);
    assert_eq!(
        (u64_at(&memory, OUT), u64_at(&memory, OUT + 8)),
        (0x3000, 0x3000)
    );
    assert_eq!(call(PROGRESS, vec![1, IDS, 3, OUT]), BAD_CHUNK);
    assert_eq!(call(LANGUAGE, vec![1, SCRATCH]), 0);
    assert_eq!(u64_at(&memory, SCRATCH), 1 << 62);
    assert_eq!(call(CLOSE, vec![1]), 0);
    assert_eq!(call(TERMINATE, vec![]), 0);
    assert_eq!(call(TERMINATE, vec![]), NOT_INITIALIZED);
    assert_eq!(call(CLOSE, vec![1]), NOT_INITIALIZED);
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn malformed_arguments_are_refused_in_order() {
    let (registry, memory, root) = setup("arguments", Some(&chunk_file()));
    let call = |nid, args| query(&registry, "libScePlayGo", nid, args, &memory);
    assert_eq!(call(INITIALIZE, vec![0]), BAD_POINTER);
    memory.lock().expect("memory")[8..12].copy_from_slice(&0x1f_ffffu32.to_le_bytes());
    assert_eq!(call(INITIALIZE, vec![PARAMS]), BAD_SIZE);
    memory.lock().expect("memory")[0..12].fill(0);
    assert_eq!(call(INITIALIZE, vec![PARAMS]), BAD_POINTER);
    assert_eq!(call(LOCUS, vec![2, 0, 0, 0]), BAD_HANDLE);
    assert_eq!(call(LOCUS, vec![1, 0, 2, LOCI]), BAD_POINTER);
    assert_eq!(call(LOCUS, vec![1, IDS, 0, LOCI]), BAD_SIZE);
    assert_eq!(call(LOCUS, vec![1, IDS, 2, LOCI]), NOT_INITIALIZED);
    assert_eq!(call(CHUNK_ID, vec![1, LIST, 2, 0]), BAD_POINTER);
    assert_eq!(call(CHUNK_ID, vec![1, LIST, 0, ENTRIES]), BAD_SIZE);
    assert_eq!(call(OPEN, vec![0, 0]), BAD_POINTER);
    assert_eq!(call(OPEN, vec![HANDLE, SCRATCH]), INVALID);
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn without_a_chunk_file_the_title_does_not_use_playgo() {
    let (registry, memory, root) = setup("absent", None);
    let call = |nid, args| query(&registry, "libScePlayGo", nid, args, &memory);
    assert_eq!(call(INITIALIZE, vec![PARAMS]), 0);
    assert_eq!(call(OPEN, vec![HANDLE, 0]), NOT_SUPPORTED);
    memory.lock().expect("memory")[0x70..0x74].fill(0xff);
    assert_eq!(call(CHUNK_ID, vec![1, LIST, 8, ENTRIES]), 0);
    assert_eq!(read(&memory, ENTRIES, 4), [0, 0, 0, 0]);
    assert_eq!(call(LOCUS, vec![1, IDS, 1, LOCI]), NOT_SUPPORTED);
    assert_eq!(call(PROGRESS, vec![1, IDS, 1, OUT]), BAD_CHUNK);
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn speed_language_and_download_lists() {
    let (registry, memory, root) = setup("settings", Some(&chunk_file()));
    let call = |nid, args| query(&registry, "libScePlayGo", nid, args, &memory);
    assert_eq!(call(INITIALIZE, vec![PARAMS]), 0);
    assert_eq!(call(SPEED, vec![1, SCRATCH]), 0);
    assert_eq!(read(&memory, SCRATCH, 4), [1, 0, 0, 0]);
    assert_eq!(call(SET_SPEED, vec![1, 2]), 0);
    assert_eq!(call(SET_SPEED, vec![1, 3]), INVALID);
    assert_eq!(call(SPEED, vec![1, SCRATCH]), 0);
    assert_eq!(read(&memory, SCRATCH, 4), [2, 0, 0, 0]);
    assert_eq!(call(SET_LANGUAGE, vec![1, 0x30]), 0);
    assert_eq!(call(LANGUAGE, vec![1, SCRATCH]), 0);
    assert_eq!(u64_at(&memory, SCRATCH), 0x30);
    memory.lock().expect("memory")[0x40..0x48].fill(0xff);
    assert_eq!(call(ETA, vec![1, IDS, 1, OUT]), 0);
    assert_eq!(u64_at(&memory, OUT), 0);
    assert_eq!(call(ETA, vec![1, IDS, 0, OUT]), BAD_SIZE);
    memory.lock().expect("memory")[0x70..0x74].fill(0xff);
    assert_eq!(call(TODO, vec![1, LIST, 4, ENTRIES]), 0);
    assert_eq!(read(&memory, ENTRIES, 4), [0, 0, 0, 0]);
    assert_eq!(call(PREFETCH, vec![1, IDS, 1, 3]), 0);
    assert_eq!(call(PREFETCH, vec![1, IDS, 1, 1]), BAD_LOCUS);
    std::fs::remove_dir_all(root).expect("remove");
}

/// A chunk file that contradicts itself stops the run naming the file, never a guessed table.
#[test]
fn a_malformed_chunk_file_fails_by_name() {
    let mut file = chunk_file();
    file[0xdc..0xe0].copy_from_slice(&0x1000u32.to_le_bytes());
    let (registry, memory, root) = setup("malformed", Some(&file));
    let args = support::QueryArgs {
        integers: vec![PARAMS],
        memory: Arc::clone(&memory),
    };
    let error = registry
        .call(os::Call {
            backend: os::Backend::Native,
            thread: 1,
            module: "libScePlayGo",
            nid: INITIALIZE,
            caller: 0x4000,
            args: &args,
        })
        .expect_err("malformed");
    assert!(
        format!("{error:?}").contains("playgo mchunk attributes"),
        "{error:?}"
    );
    std::fs::remove_dir_all(root).expect("remove");
}
