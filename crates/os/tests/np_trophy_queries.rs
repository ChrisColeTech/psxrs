#![allow(clippy::expect_used)]

//! libSceNpTrophy: handle and context tables with their limits, registration over a trophy
//! package's directory, the unlocked set, unlocking, and icon copies.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use support::{fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libSceNpTrophy";
const CREATE_HANDLE: &str = "q7U6tEAQf7c";
const DESTROY_HANDLE: &str = "GNcF4oidY0Y";
const ABORT_HANDLE: &str = "aTnHs7W-9Uk";
const CREATE_CONTEXT: &str = "XbkjbobZlCY";
const DESTROY_CONTEXT: &str = "E1Wrwd07Lr8";
const REGISTER: &str = "TJCAxto9SEU";
const UNLOCK_STATE: &str = "LHuSmO3SLd8";
const UNLOCK: &str = "28xmRUFao68";
const GAME_ICON: &str = "HLwz1fRIycA";
const GROUP_ICON: &str = "w4uMPmErD4I";
const TROPHY_ICON: &str = "eBL+l6HG9xk";
const INVALID_ARGUMENT: u64 = 0x8055_1604;
const INSUFFICIENT_BUFFER: u64 = 0x8055_1605;
const INVALID_HANDLE: u64 = 0x8055_1608;
const INVALID_CONTEXT: u64 = 0x8055_1609;
const INVALID_TROPHY_ID: u64 = 0x8055_160a;
const ALREADY_UNLOCKED: u64 = 0x8055_160c;
const NOT_REGISTERED: u64 = 0x8055_160f;
const ALREADY_REGISTERED: u64 = 0x8055_1610;
const CONTEXT_ALREADY_EXISTS: u64 = 0x8055_1613;
const ICON_NOT_FOUND: u64 = 0x8055_1614;
const BAD_PACKAGE: u64 = 0x8055_1616;
const NOT_UNLOCKED: u64 = 0x8055_161a;
const CONTEXT_EXCEEDS_MAX: u64 = 0x8055_1623;
const HANDLE_EXCEEDS_MAX: u64 = 0x8055_1624;
const NOT_INSTALLED: u64 = 0x8055_1626;
const OUT: u64 = 0x1000;
const SIZE: u64 = 0x1010;
const BUFFER: u64 = 0x1020;

/// A trophy package with the game icon and three trophy icons; `TROP004.PNG` is past a gap.
fn package() -> Vec<u8> {
    let files: [(&str, &[u8]); 5] = [
        ("ICON0.PNG", b"game-icon"),
        ("TROP000.PNG", b"t0"),
        ("TROP001.PNG", b"t1"),
        ("TROP002.PNG", b"trophy-two"),
        ("TROP004.PNG", b"t4"),
    ];
    let mut bytes = vec![0u8; 0x60 + files.len() * 0x40];
    bytes[..4].copy_from_slice(&[0xdc, 0xa2, 0x4d, 0x00]);
    bytes[0x10..0x14].copy_from_slice(&(files.len() as u32).to_be_bytes());
    bytes[0x14..0x18].copy_from_slice(&0x40u32.to_be_bytes());
    for (index, (name, data)) in files.iter().enumerate() {
        let at = 0x60 + index * 0x40;
        let offset = bytes.len() as u64;
        bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
        bytes[at + 32..at + 40].copy_from_slice(&offset.to_be_bytes());
        bytes[at + 40..at + 48].copy_from_slice(&(data.len() as u64).to_be_bytes());
        bytes.extend_from_slice(data);
    }
    bytes
}

/// A registry over an `/app0` whose `trophy00.trp` is `trp` (none when `None`).
fn fixture(test: &str, trp: Option<&[u8]>) -> (PathBuf, os::Registry, Arc<Mutex<Vec<u8>>>) {
    let root = std::env::temp_dir().join(format!("psxrs-trophy-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("sce_sys/trophy")).expect("folder");
    if let Some(trp) = trp {
        std::fs::write(root.join("sce_sys/trophy/trophy00.trp"), trp).expect("trp");
    }
    let mut registry = fixture_registry();
    os::register_np_trophy(&mut registry, os::Vfs::new(root.clone())).expect("trophy");
    (root, registry, fixture_memory(0x100))
}

fn word(memory: &Mutex<Vec<u8>>, at: u64) -> u32 {
    let start = (at - 0x1000) as usize;
    let bytes = &memory.lock().expect("memory")[start..start + 4];
    u32::from_le_bytes(bytes.try_into().expect("four bytes"))
}

fn put(memory: &Mutex<Vec<u8>>, at: u64, value: u64) {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + 8].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn handles_and_contexts_are_slot_ids_with_limits() {
    let (root, registry, memory) = fixture("tables", None);
    let call = |nid, args| query(&registry, LIBRARY, nid, args, &memory);
    assert_eq!(call(CREATE_HANDLE, vec![0]), INVALID_ARGUMENT);
    for expected in 1..=4 {
        assert_eq!(call(CREATE_HANDLE, vec![OUT]), 0);
        assert_eq!(word(&memory, OUT), expected);
    }
    assert_eq!(call(CREATE_HANDLE, vec![OUT]), HANDLE_EXCEEDS_MAX);
    assert_eq!(call(DESTROY_HANDLE, vec![2]), 0);
    assert_eq!(call(DESTROY_HANDLE, vec![2]), INVALID_HANDLE);
    assert_eq!(call(ABORT_HANDLE, vec![2]), INVALID_HANDLE);
    assert_eq!(call(ABORT_HANDLE, vec![3]), 0);
    for bad in [0, 5, u64::from(u32::MAX)] {
        assert_eq!(call(DESTROY_HANDLE, vec![bad]), INVALID_HANDLE);
    }
    assert_eq!(call(CREATE_HANDLE, vec![OUT]), 0);
    assert_eq!(word(&memory, OUT), 2, "the lowest free slot is reused");

    assert_eq!(call(CREATE_CONTEXT, vec![0, 1, 0, 0]), INVALID_ARGUMENT);
    assert_eq!(call(CREATE_CONTEXT, vec![OUT, 1, 0, 1]), INVALID_ARGUMENT);
    for label in 0..8 {
        assert_eq!(call(CREATE_CONTEXT, vec![OUT, 1, label, 0]), 0);
        assert_eq!(u64::from(word(&memory, OUT)), label + 1);
    }
    assert_eq!(
        call(CREATE_CONTEXT, vec![OUT, 1, 9, 0]),
        CONTEXT_EXCEEDS_MAX
    );
    assert_eq!(call(DESTROY_CONTEXT, vec![8]), 0);
    assert_eq!(call(DESTROY_CONTEXT, vec![8]), INVALID_CONTEXT);
    assert_eq!(call(DESTROY_CONTEXT, vec![0]), INVALID_CONTEXT);
    let again = call(CREATE_CONTEXT, vec![OUT, 1, 3, 0]);
    assert_eq!(again, CONTEXT_ALREADY_EXISTS);
    assert_eq!(call(CREATE_CONTEXT, vec![OUT, 2, 3, 0]), 0, "another user");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_registered_context_counts_unlocks_and_copies_icons() {
    let (root, registry, memory) = fixture("data", Some(&package()));
    let call = |nid, args| query(&registry, LIBRARY, nid, args, &memory);
    assert_eq!(call(CREATE_HANDLE, vec![OUT]), 0);
    assert_eq!(call(CREATE_CONTEXT, vec![OUT, 1, 0, 0]), 0);
    assert_eq!(call(UNLOCK_STATE, vec![1, 1, BUFFER, OUT]), NOT_REGISTERED);
    assert_eq!(call(REGISTER, vec![1, 1, 1]), INVALID_ARGUMENT);
    assert_eq!(call(REGISTER, vec![2, 1, 0]), INVALID_CONTEXT);
    assert_eq!(call(REGISTER, vec![1, 2, 0]), INVALID_HANDLE);
    assert_eq!(call(REGISTER, vec![1, 1, 0]), 0);
    assert_eq!(call(REGISTER, vec![1, 1, 0]), ALREADY_REGISTERED);

    assert_eq!(call(UNLOCK_STATE, vec![1, 1, 0, OUT]), INVALID_ARGUMENT);
    assert_eq!(call(UNLOCK_STATE, vec![1, 1, BUFFER, OUT]), 0);
    assert_eq!(word(&memory, OUT), 3, "three consecutive trophy icons");
    assert_eq!(word(&memory, BUFFER), 0);
    assert_eq!(call(TROPHY_ICON, vec![1, 1, 2, 0, SIZE]), NOT_UNLOCKED);
    assert_eq!(call(UNLOCK, vec![1, 1, 2, 0]), INVALID_ARGUMENT);
    assert_eq!(call(UNLOCK, vec![1, 1, 3, OUT]), INVALID_TROPHY_ID);
    assert_eq!(call(UNLOCK, vec![1, 1, 2, OUT]), 0);
    assert_eq!(word(&memory, OUT), u32::MAX, "no platinum was earned");
    assert_eq!(call(UNLOCK, vec![1, 1, 2, OUT]), ALREADY_UNLOCKED);
    assert_eq!(call(UNLOCK_STATE, vec![1, 1, BUFFER, OUT]), 0);
    assert_eq!(word(&memory, BUFFER), 0b100);

    // A null buffer reports the size; a small buffer is refused; then the bytes are copied.
    assert_eq!(call(GAME_ICON, vec![1, 1, 0, 0]), INVALID_ARGUMENT);
    assert_eq!(call(GAME_ICON, vec![1, 1, 0, SIZE]), 0);
    assert_eq!(word(&memory, SIZE), 9);
    put(&memory, SIZE, 4);
    assert_eq!(
        call(GAME_ICON, vec![1, 1, BUFFER, SIZE]),
        INSUFFICIENT_BUFFER
    );
    put(&memory, SIZE, 64);
    assert_eq!(call(TROPHY_ICON, vec![1, 1, 2, BUFFER, SIZE]), 0);
    assert_eq!(word(&memory, SIZE), 10);
    let copied = memory.lock().expect("memory")[0x20..0x2a].to_vec();
    assert_eq!(copied, b"trophy-two");
    assert_eq!(call(GROUP_ICON, vec![1, 1, 0, 0, SIZE]), ICON_NOT_FOUND);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_missing_or_broken_trophy_package_is_named_by_its_error() {
    let (root, registry, memory) = fixture("missing", None);
    let call = |nid, args| query(&registry, LIBRARY, nid, args, &memory);
    assert_eq!(call(CREATE_HANDLE, vec![OUT]), 0);
    assert_eq!(call(CREATE_CONTEXT, vec![OUT, 1, 0, 0]), 0);
    assert_eq!(call(REGISTER, vec![1, 1, 0]), NOT_INSTALLED);
    let _ = std::fs::remove_dir_all(root);
    let mut torn = package();
    torn.truncate(0x60 + 0x40 + 7);
    for (test, bytes) in [("junk", &b"not a trophy package"[..]), ("torn", &torn)] {
        let (root, registry, memory) = fixture(test, Some(bytes));
        let call = |nid, args| query(&registry, LIBRARY, nid, args, &memory);
        assert_eq!(call(CREATE_HANDLE, vec![OUT]), 0);
        assert_eq!(call(CREATE_CONTEXT, vec![OUT, 1, 0, 0]), 0);
        assert_eq!(call(REGISTER, vec![1, 1, 0]), BAD_PACKAGE, "{test}");
        let _ = std::fs::remove_dir_all(root);
    }
}
