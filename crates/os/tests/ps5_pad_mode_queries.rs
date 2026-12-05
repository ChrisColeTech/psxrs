#![allow(clippy::expect_used)]

//! `scePadSetVibrationMode`: its answers in the references' order, and the mode they differ on,
//! which stops by name.

#[allow(dead_code)]
mod support;

use std::sync::Arc;

use os::{Backend, Call, PadInput, Registry};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libScePad";
const MODE: &str = "W2G-yoyMF5U";
const INVALID_ARG: u64 = 0x8092_0001;
const INVALID_HANDLE: u64 = 0x8092_0003;
const NOT_INITIALIZED: u64 = 0x8092_0005;

fn registry() -> Registry {
    let mut registry = fixture_registry();
    os::register_pad(&mut registry, Arc::new(PadInput::default())).expect("pad");
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    registry
}

#[test]
fn a_vibration_mode_is_checked_in_order() {
    let registry = registry();
    let memory = fixture_memory(16);
    let call = |nid: &str, arguments: Vec<u64>| query(&registry, LIBRARY, nid, arguments, &memory);
    assert_eq!(call(MODE, vec![1, 0]), NOT_INITIALIZED);
    assert_eq!(call("hv1luiJrqQM", vec![]), 0);
    assert_eq!(call(MODE, vec![1, 3]), INVALID_HANDLE, "not open");
    assert_eq!(call("xk0AcarP3V4", vec![1, 0, 0, 0]), 1);
    let cases = [
        (9, u64::MAX, INVALID_ARG),
        (9, 0, INVALID_ARG),
        (9, 1, INVALID_HANDLE),
        (9, 4, INVALID_HANDLE),
        (1, 0, INVALID_ARG),
        (1, 1, 0),
        (1, 2, 0),
        (1, 3, 0),
        (1, 5, 0),
        (1, 6, INVALID_ARG),
    ];
    for (handle, mode, expected) in cases {
        let answer = call(MODE, vec![handle, mode]);
        assert_eq!(answer, expected, "handle {handle} mode {mode:#x}");
    }
}

/// `scePadIsRemoteController`: an unknown handle, then a null output, refused; the open pad is
/// local, so `false` is written over whatever was there.
#[test]
fn the_open_pad_is_a_local_controller() {
    let registry = registry();
    let memory = fixture_memory(16);
    let call = |arguments: Vec<u64>| query(&registry, LIBRARY, "fCWdlnmB1Ks", arguments, &memory);
    query(&registry, LIBRARY, "hv1luiJrqQM", vec![], &memory);
    assert_eq!(call(vec![1, 0x1000]), INVALID_HANDLE, "not open");
    query(&registry, LIBRARY, "xk0AcarP3V4", vec![1, 0, 0, 0], &memory);
    assert_eq!(call(vec![9, 0x1000]), INVALID_HANDLE);
    assert_eq!(call(vec![1, 0]), INVALID_ARG);
    memory.lock().expect("memory")[0] = 0xa5;
    assert_eq!(call(vec![1, 0x1000]), 0);
    assert_eq!(memory.lock().expect("memory")[0], 0);
}

/// Trigger effects: the handle, the pointer, the mask and each masked mode are checked; the
/// state reads 0 for both triggers (no effect runs on the host's pad).
#[test]
fn trigger_effects_are_checked_and_no_effect_runs() {
    let registry = registry();
    let memory = fixture_memory(0x100);
    let call = |nid: &str, arguments: Vec<u64>| query(&registry, LIBRARY, nid, arguments, &memory);
    let (set, state) = ("2JgFB2n9oUM", "znaWI0gpuo8");
    assert_eq!(call(state, vec![1, 0x1080]), NOT_INITIALIZED);
    call("hv1luiJrqQM", vec![]);
    assert_eq!(call(set, vec![1, 0x1000]), INVALID_HANDLE, "not open");
    call("xk0AcarP3V4", vec![1, 0, 0, 0]);
    assert_eq!(call(set, vec![1, 0]), INVALID_ARG);
    let write = |at: usize, bytes: &[u8]| {
        memory.lock().expect("memory")[at..at + bytes.len()].copy_from_slice(bytes);
    };
    write(0, &[4]);
    assert_eq!(call(set, vec![1, 0x1000]), INVALID_ARG, "mask bit 2");
    write(0, &[2]);
    write(8, &7u32.to_le_bytes());
    assert_eq!(call(set, vec![1, 0x1000]), 0, "L2's mode is not masked in");
    write(64, &7u32.to_le_bytes());
    assert_eq!(call(set, vec![1, 0x1000]), INVALID_ARG, "R2 mode 7");
    write(64, &6u32.to_le_bytes());
    assert_eq!(call(set, vec![1, 0x1000]), 0);
    write(0x80, &[0xa5; 8]);
    assert_eq!(call(state, vec![9, 0x1080]), INVALID_HANDLE);
    assert_eq!(call(state, vec![1, 0]), INVALID_ARG);
    assert_eq!(call(state, vec![1, 0x1080]), 0);
    assert_eq!(memory.lock().expect("memory")[0x80..0x88], [0; 8]);
}

#[test]
fn the_mode_the_references_differ_on_stops_by_name() {
    let registry = registry();
    let memory = fixture_memory(16);
    query(&registry, LIBRARY, "hv1luiJrqQM", vec![], &memory);
    query(&registry, LIBRARY, "xk0AcarP3V4", vec![1, 0, 0, 0], &memory);
    let args = QueryArgs {
        integers: vec![1, 4],
        memory: Arc::clone(&memory),
    };
    let error = registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: LIBRARY,
            nid: MODE,
            caller: 0x4000,
            args: &args,
        })
        .expect_err("mode 4");
    let text = error.to_string();
    assert!(
        text.contains("scePadSetVibrationMode") && text.contains("mode 4"),
        "{text}"
    );
}
