#![allow(clippy::expect_used)]

//! The add-on content calls GTA VI imports, with no add-on installed: NOT_INITIALIZED before
//! Initialize, PARAMETER for a null output or a label with padding, then NOT_FOUND; nothing
//! is written.

#[allow(dead_code)]
mod support;

use support::{fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libSceAppContent";
const INITIALIZE: &str = "R9lA82OraNs";
const MOUNT: &str = "VANhIWcqYak";
const UNMOUNT: &str = "3rHWaV-1KC4";
const DELETE: &str = "ZiATpP9gEkA";
const ENQUEUE: &str = "7gxh+5QubhY";
const PROGRESS: &str = "5bvvbUSiFs4";
const NOT_INITIALIZED: u64 = 0x80d9_0001;
const PARAMETER: u64 = 0x80d9_0002;
const NOT_FOUND: u64 = 0x80d9_0005;
const LABEL: u64 = 0x1040;
const OUT: u64 = 0x1080;

#[test]
fn no_addon_is_found_mounted_or_downloaded() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let call = |nid: &str, arguments: [u64; 3]| {
        query(&registry, LIBRARY, nid, arguments.to_vec(), &memory)
    };
    for nid in [MOUNT, DELETE, ENQUEUE, PROGRESS] {
        assert_eq!(call(nid, [0, LABEL, OUT]), NOT_INITIALIZED, "{nid}");
    }
    assert_eq!(call(UNMOUNT, [OUT, 0, 0]), NOT_INITIALIZED);
    assert_eq!(call(INITIALIZE, [0x1000, 0x1010, 0]), 0);
    memory.lock().expect("memory").fill(0xa5);
    let label = |padding: u8| {
        let mut bytes = [0u8; 20];
        bytes[..17].copy_from_slice(b"ADDCONT0000000001");
        bytes[17] = padding;
        memory.lock().expect("memory")[0x40..0x54].copy_from_slice(&bytes);
    };
    label(0);
    let before = memory.lock().expect("memory").clone();
    for nid in [MOUNT, DELETE, ENQUEUE, PROGRESS] {
        assert_eq!(call(nid, [0, LABEL, OUT]), NOT_FOUND, "{nid}");
        assert_eq!(call(nid, [0, 0, OUT]), PARAMETER, "{nid}: no label");
    }
    for nid in [MOUNT, PROGRESS] {
        assert_eq!(call(nid, [0, LABEL, 0]), PARAMETER, "{nid}: no output");
    }
    assert_eq!(
        call(DELETE, [0, LABEL, 0]),
        NOT_FOUND,
        "Delete has no output"
    );
    assert_eq!(call(UNMOUNT, [OUT, 0, 0]), NOT_FOUND);
    assert_eq!(call(UNMOUNT, [0, 0, 0]), PARAMETER);
    assert_eq!(*memory.lock().expect("memory"), before);
    label(1);
    for nid in [MOUNT, DELETE, ENQUEUE, PROGRESS] {
        assert_eq!(call(nid, [0, LABEL, OUT]), PARAMETER, "{nid}: padding");
    }
}
