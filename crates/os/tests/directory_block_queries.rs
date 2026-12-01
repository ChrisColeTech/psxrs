#![allow(clippy::expect_used)]

//! A directory larger than the title's buffer, read in parts by both calls, on a single mount
//! and on layered ones: each read is whole records, and every name comes back once.

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::{FileSource, LayeredMount, Listing, Mount, Node, Registry, Vfs};
use support::{fixture_memory, fixture_registry, query};

const OPEN: &str = "1G3lF1Gg1k8";
const ENTRIES: &str = "taRWhTJFTgE";
const DENTS: &str = "j2AIqSqJP0w";
const PATH: u64 = 0x1000;
const BASE: u64 = 0x1100;
const BUFFER: u64 = 0x1200;

/// A mount whose one folder, `big`, holds files with these names. (Files of the longest
/// names would not fit a path on this host.)
#[derive(Debug)]
struct Names(Vec<String>);

impl Mount for Names {
    fn node(&self, relative: &str) -> Result<Option<Node>, String> {
        let directory = relative.is_empty() || relative == "big";
        Ok(directory.then_some(Node::Directory { modified: 0 }))
    }

    fn open(&self, _: &str) -> Result<Option<Box<dyn FileSource>>, String> {
        Ok(None)
    }

    fn list(&self, relative: &str) -> Result<Option<Listing>, String> {
        let files = || self.0.iter().map(|name| (name.clone(), false)).collect();
        Ok((relative == "big").then(files))
    }
}

/// Like `assets/museum/manuals`: 249 names of 18 to 31 bytes.
fn manuals() -> Vec<String> {
    let name = |index: usize| format!("man_{index:03}_{}.jpg", "x".repeat(6 + index % 14));
    (0..249).map(name).collect()
}

/// Names of each length from 4 to 255 bytes.
fn every_length() -> Vec<String> {
    (4..=255)
        .map(|length: usize| format!("{length:03}{}", "n".repeat(length - 3)))
        .collect()
}

/// The names in one read, whose records must end where it does.
fn names(memory: &Mutex<Vec<u8>>, length: usize) -> Vec<String> {
    let memory = memory.lock().expect("memory");
    let bytes = &memory[(BUFFER - 0x1000) as usize..][..length];
    let (mut at, mut found) = (0, Vec::new());
    while at < length {
        assert!(at + 8 <= length, "a record's head passes the read");
        let record = usize::from(u16::from_le_bytes([bytes[at + 4], bytes[at + 5]]));
        assert!(
            record >= 12 && at + record <= length,
            "a record passes the read"
        );
        let name = &bytes[at + 8..at + 8 + usize::from(bytes[at + 7])];
        found.push(String::from_utf8(name.to_vec()).expect("a name"));
        at += record;
    }
    found
}

/// Opens and reads the folder to its end with a buffer of `length` bytes.
fn read_all(registry: &Registry, nid: &str, length: u64) -> Vec<String> {
    let memory = fixture_memory(0x3000);
    memory.lock().expect("memory")[..10].copy_from_slice(b"/app0/big\0");
    let call = |nid, args| query(registry, "libkernel", nid, args, &memory);
    let directory = call(OPEN, vec![PATH, 0x2_0000, 0]);
    let (mut found, mut position) = (Vec::new(), 0u64);
    loop {
        // What is past the buffer is not the directory's.
        memory.lock().expect("memory")[0x200..].fill(0xaf);
        let read = call(nid, vec![directory, BUFFER, length, BASE]);
        assert!(read <= length && read.is_multiple_of(512), "{read} bytes");
        if nid == ENTRIES {
            let base = memory.lock().expect("memory")[0x100..0x108].to_vec();
            assert_eq!(base, position.to_le_bytes(), "the position before it");
        }
        let end = 0x200 + read as usize;
        assert_eq!(memory.lock().expect("memory")[end], 0xaf, "no more written");
        if read == 0 {
            return found;
        }
        found.extend(names(&memory, read as usize));
        position += read;
    }
}

#[test]
fn every_name_of_a_large_directory_comes_back_once() {
    for names in [manuals(), every_length()] {
        let mut expected = names.clone();
        expected.sort();
        let (even, odd): (Vec<_>, Vec<_>) = expected
            .iter()
            .cloned()
            .enumerate()
            .partition(|it| it.0 % 2 == 0);
        let half = |part: Vec<(usize, String)>| -> Arc<dyn Mount> {
            Arc::new(Names(part.into_iter().map(|(_, name)| name).collect()))
        };
        let single: Arc<dyn Mount> = Arc::new(Names(expected.clone()));
        let layered: Arc<dyn Mount> = Arc::new(LayeredMount::new(vec![half(even), half(odd)]));
        for mount in [single, layered] {
            let mut registry = fixture_registry();
            os::register_files(&mut registry, Vfs::mounted(mount)).expect("files");
            for nid in [ENTRIES, DENTS] {
                for length in [512, 600, 4096, 5000] {
                    let found = read_all(&registry, nid, length);
                    assert_eq!(found, expected, "{nid} with {length} bytes");
                }
            }
        }
    }
}
