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
