#![allow(clippy::expect_used)]

//! Sticks and part-pressed triggers as `scePadRead` and `scePadReadState` write them, with the
//! functions a PS4 title has and those a PS5 title has.

#[allow(dead_code)]
mod support;

use std::sync::Arc;

use os::{PadAxes, PadButton, PadInput, Registry};
use support::{fixture_memory, fixture_registry, query};

const LIBRARY: &str = "libScePad";
const BUFFER: u64 = 0x1000;
const DATA: usize = 120;

fn registry(ps5: bool, input: &Arc<PadInput>) -> Registry {
    let mut registry = fixture_registry();
    os::register_pad(&mut registry, Arc::clone(input)).expect("pad");
    if ps5 {
        os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    }
    registry
}

#[test]
fn every_value_of_every_axis_is_read_as_it_was_set() {
    for ps5 in [false, true] {
        let input = Arc::new(PadInput::default());
        let registry = registry(ps5, &input);
        let memory = fixture_memory(DATA * 64);
        let call = |nid: &str, arguments: Vec<u64>| {
            query(&registry, LIBRARY, nid, arguments, &memory) as usize
        };
        let axes_at = |index: usize| {
            let bytes = memory.lock().expect("memory");
            let start = index * DATA + 4;
            <[u8; 6]>::try_from(&bytes[start..start + 6]).expect("axes")
        };
        assert_eq!(call("hv1luiJrqQM", vec![]), 0);
        assert_eq!(call("xk0AcarP3V4", vec![1, 0, 0, 0]), 1);
        assert_eq!(call("YndgXqQVV7c", vec![1, BUFFER]), 0);
        assert_eq!(axes_at(0), [128, 128, 128, 128, 0, 0], "at rest");
        for value in 0..=255u8 {
            let other = 255 - value;
            input.set_axes(PadAxes {
                left: (value, other),
                right: (other, value),
                l2: value,
                r2: other,
            });
            let wanted = [value, other, other, value, value, other];
            assert_eq!(call("YndgXqQVV7c", vec![1, BUFFER]), 0);
            assert_eq!(axes_at(0), wanted, "scePadReadState, PS5 {ps5}");
            assert_eq!(call("q1cHNfGycLI", vec![1, BUFFER, 64]), 1);
            assert_eq!(axes_at(0), wanted, "scePadRead, PS5 {ps5}");
        }
    }
}

/// A pull beside its button stays as deep as it is; the button alone is a full pull. Each change
/// is a sample of its own.
#[test]
fn a_part_pressed_trigger_stays_so_beside_its_button() {
    let input = Arc::new(PadInput::default());
    let registry = registry(false, &input);
    let memory = fixture_memory(DATA * 64);
    let call = |nid: &str, arguments: Vec<u64>| query(&registry, LIBRARY, nid, arguments, &memory);
    call("hv1luiJrqQM", vec![]);
    call("xk0AcarP3V4", vec![1, 0, 0, 0]);
    input.set_axes(PadAxes {
        l2: 128,
        ..PadAxes::default()
    });
    input.set_button(PadButton::L2, true);
    input.set_axes(PadAxes::default());
    assert_eq!(call("q1cHNfGycLI", vec![1, BUFFER, 64]), 3);
    let bytes = memory.lock().expect("memory");
    let sample = |index: usize| (bytes[index * DATA + 1], bytes[index * DATA + 8]);
    assert_eq!(
        [sample(0), sample(1), sample(2)],
        [(0, 128), (1, 128), (1, 255)]
    );
}
