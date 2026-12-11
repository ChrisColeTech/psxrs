#![allow(clippy::expect_used)]

//! The PS5-only service getters: system service flags and luminance, user settings and
//! presets, the random source, the console-mode queries and the thread-atexit module pins.

mod support;

use std::sync::Mutex;

use support::{fixture_memory, fixture_registry, query};

const SYSTEM: &str = "libSceSystemService";
const USER: &str = "libSceUserService";
const KERNEL: &str = "libkernel";
const USER_ID: u64 = 0x1000_0000;
const OUT: u64 = 0x1000;

fn bytes(memory: &Mutex<Vec<u8>>, offset: usize, length: usize) -> Vec<u8> {
    memory.lock().expect("memory")[offset..offset + length].to_vec()
}

#[test]
fn the_notice_screen_flag_is_false_until_set() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    memory.lock().expect("memory")[0] = 0xaa;
    let call = |nid, args| query(&registry, SYSTEM, nid, args, &memory);
    assert_eq!(call("3RQ5aQfnstU", vec![0]), 0x80a1_0003);
    assert_eq!(call("3RQ5aQfnstU", vec![OUT]), 0);
    assert_eq!(bytes(&memory, 0, 2), [0, 0]);
    assert_eq!(call("8Lo6Zv94aho", vec![]), 0);
    assert_eq!(call("3RQ5aQfnstU", vec![OUT]), 0);
    assert_eq!(bytes(&memory, 0, 1), [0]);
    assert_eq!(call("Q3utJvma4Mo", vec![]), 0);
    assert_eq!(call("3RQ5aQfnstU", vec![OUT]), 0);
    assert_eq!(bytes(&memory, 0, 2), [1, 0]);
    assert_eq!(call("XbbJC3E+L5M", vec![]), 0);
}

#[test]
fn the_tone_map_luminance_is_three_floats() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let call = |args| query(&registry, SYSTEM, "mPpPxv5CZt4", args, &memory);
    assert_eq!(call(vec![0]), 0x80a1_0003);
    assert_eq!(call(vec![OUT]), 0);
    let mut expected = Vec::new();
    for value in [80.0f32, 1000.0, 0.0] {
        expected.extend_from_slice(&value.to_le_bytes());
    }
    assert_eq!(bytes(&memory, 0, 12), expected);
    assert_eq!(bytes(&memory, 12, 4), [0; 4]);
    // An unwritable output is the parameter error, not a host failure.
    assert_eq!(call(vec![0x9000_0000]), 0x80a1_0003);
}

#[test]
fn user_settings_check_the_pointer_then_the_user() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let call = |nid, args| query(&registry, USER, nid, args, &memory);
    for (nid, value) in [
        ("rnEhHqG-4xo", 0i32),
        ("ZKJtxdgvzwg", 0),
        ("-3Y5GO+-i78", 1),
        ("qWYHOFwqCxY", 1),
        ("hD-H81EN9Vg", 0),
        ("O6IW1-Dwm-w", 0),
        ("woNpu+45RLk", 9),
    ] {
        memory.lock().expect("memory")[..4].copy_from_slice(&[0xee; 4]);
        assert_eq!(call(nid, vec![USER_ID + 1, 0]), 0x8096_0005, "{nid}");
        assert_eq!(call(nid, vec![USER_ID + 1, OUT]), 0x8096_0009, "{nid}");
        assert_eq!(bytes(&memory, 0, 4), [0xee; 4], "{nid}");
        assert_eq!(call(nid, vec![USER_ID, OUT]), 0, "{nid}");
        assert_eq!(bytes(&memory, 0, 4), value.to_le_bytes(), "{nid}");
    }
}

#[test]
fn game_presets_clear_the_callers_size_and_report_the_full_one() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let call = |args| query(&registry, USER, "-sD02mFDBh4", args, &memory);
    assert_eq!(call(vec![USER_ID, 0]), 0x8096_0005);
    assert_eq!(call(vec![USER_ID + 2, OUT]), 0x8096_0009);
    // A caller size of 16: sixteen bytes are written, the first eight the full size 40.
    memory.lock().expect("memory").fill(0xcc);
    memory.lock().expect("memory")[..8].copy_from_slice(&16u64.to_le_bytes());
    assert_eq!(call(vec![USER_ID, OUT]), 0);
    assert_eq!(bytes(&memory, 0, 8), 40u64.to_le_bytes());
    assert_eq!(bytes(&memory, 8, 8), [0; 8]);
    assert_eq!(bytes(&memory, 16, 4), [0xcc; 4]);
    // Size 0 and an oversized one both mean the full structure.
    for given in [0u64, 4096] {
        memory.lock().expect("memory").fill(0xcc);
        memory.lock().expect("memory")[..8].copy_from_slice(&given.to_le_bytes());
        assert_eq!(call(vec![USER_ID, OUT]), 0);
        assert_eq!(bytes(&memory, 8, 32), [0; 32]);
        assert_eq!(bytes(&memory, 40, 4), [0xcc; 4]);
    }
}

// Windows-only until M2: the macOS host-service arm (docs/13 §4.1).
#[cfg(windows)]
#[test]
fn random_bytes_are_bounded_and_fill_the_buffer() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let call = |args| query(&registry, "libSceRandom", "PI7jIZj4pcE", args, &memory);
    assert_eq!(call(vec![0, 0]), 0x817c_0016);
    assert_eq!(call(vec![OUT, 65]), 0x817c_0016);
    assert_eq!(call(vec![OUT, 0]), 0);
    assert_eq!(bytes(&memory, 0, 64), [0; 64]);
    assert_eq!(call(vec![OUT, 64]), 0);
    let first = bytes(&memory, 0, 64);
    assert_eq!(bytes(&memory, 64, 8), [0; 8]);
    assert_eq!(call(vec![OUT, 64]), 0);
    let second = bytes(&memory, 0, 64);
    // 64 random bytes are neither all zero nor repeated (probability 2^-512).
    assert_ne!(first, vec![0; 64]);
    assert_ne!(first, second);
}

#[test]
fn the_console_is_a_base_ps5() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    for nid in ["yu17wG8L5FI", "tU5e3f9gSiU"] {
        assert_eq!(query(&registry, KERNEL, nid, vec![], &memory), 0);
    }
}

#[test]
fn thread_atexit_pins_only_addresses_inside_a_module() {
    let mut registry = fixture_registry();
    let module = os::ModuleRecord {
        name: "eboot.bin".to_owned(),
        segments: vec![(0x40_0000, 0x1000, 5), (0x50_0000, 0x2000, 6)],
        ..os::ModuleRecord::default()
    };
    os::register_ps5(&mut registry, vec![module]).expect("ps5");
    let memory = fixture_memory(0x10);
    let call = |nid, args| query(&registry, KERNEL, nid, args, &memory);
    assert_eq!(call("Tz4RNUCBbGI", vec![0x40_0800]), 0);
    assert_eq!(call("Tz4RNUCBbGI", vec![0x50_1fff]), 0);
    assert_eq!(call("Tz4RNUCBbGI", vec![0]), u64::MAX);
    assert_eq!(call("Tz4RNUCBbGI", vec![0x50_2000]), u64::MAX);
    assert_eq!(call("8OnWXlgQlvo", vec![0]), 0);
}

#[test]
fn the_argument_queries_answer_what_the_backend_started_with() {
    let mut registry = fixture_registry();
    let memory = fixture_memory(0x10);
    // Unregistered until a backend says what it started the process with.
    assert!(!registry.contains(KERNEL, "iKJMWrAumPE"));
    let started = os::ProcessArguments {
        count: 3,
        vector: 0x3_0000_0128,
    };
    os::register_process_arguments(&mut registry, started).expect("arguments");
    assert_eq!(query(&registry, KERNEL, "iKJMWrAumPE", vec![], &memory), 3);
    assert_eq!(
        query(&registry, KERNEL, "FJmglmTMdr4", vec![], &memory),
        0x3_0000_0128
    );
}
