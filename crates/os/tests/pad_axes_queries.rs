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

/// Run the same registry queries with and without tracing. Only the child has the switch;
/// changing the test runner's environment would race the other pad tests.
#[test]
fn trace_reports_only_delivered_samples_in_guest_order() {
    const CHILD: &str = "PAD_READ_TRACE_FIXTURE";
    const SWITCH: &str = "PSXRS_DIAG_PAD_READS";
    if std::env::var_os(CHILD).is_some() {
        exercise_reads();
        return;
    }
    for enabled in [false, true] {
        let mut child = std::process::Command::new(std::env::current_exe().expect("test path"));
        child
            .arg("--exact")
            .arg("trace_reports_only_delivered_samples_in_guest_order")
            .arg("--nocapture")
            .env(CHILD, "1")
            .env_remove(SWITCH);
        if enabled {
            child.env(SWITCH, "1");
        }
        let output = child.output().expect("pad child");
        let log = String::from_utf8(output.stderr).expect("trace text");
        assert!(output.status.success(), "{log}");
        let lines: Vec<_> = log.lines().filter(|s| s.starts_with("pad-read ")).collect();
        if !enabled {
            assert!(lines.is_empty());
            continue;
        }
        assert!(lines.iter().all(|s| !s.contains("left=128,255 ")), "{log}");
        let find = |api: &str, state: &str| {
            lines
                .iter()
                .position(|s| s.contains(api) && s.contains(state))
                .unwrap_or_else(|| panic!("missing {api} {state}: {log}"))
        };
        let held = find("api=scePadReadState ", "left=128,0 ");
        let first = find("requested=4 index=0 batch=2", "left=128,0 ");
        let second = find("requested=4 index=1 batch=2", "left=128,128 ");
        let released = find("api=scePadReadState ", "calls=3 writes=3");
        assert!(held < first && first < second && second < released);
        assert!(lines[released].contains("left=128,128 "));
        assert!(lines[first].contains("connected=1"));
        assert!(lines[first].contains("api=scePadRead "));
    }
}

fn exercise_reads() {
    let input = Arc::new(PadInput::default());
    let registry = registry(false, &input);
    let memory = fixture_memory(DATA * 4);
    let call = |nid: &str, args| query(&registry, LIBRARY, nid, args, &memory);
    let read = "q1cHNfGycLI";
    let state = "YndgXqQVV7c";
    assert_eq!(call("hv1luiJrqQM", vec![]), 0);
    assert_eq!(call("xk0AcarP3V4", vec![1, 0, 0, 0]), 1);
    input.set_connected(true);
    assert_eq!(call(read, vec![1, BUFFER, 4]), 1);
    input.set_axes(PadAxes {
        left: (128, 0),
        ..PadAxes::default()
    });
    assert_eq!(call(state, vec![1, BUFFER]), 0);
    let held = memory.lock().expect("held")[..DATA].to_vec();
    assert_eq!(&held[4..8], &[128, 0, 128, 128]);
    assert_eq!(call(state, vec![1, BUFFER]), 0);
    input.set_axes(PadAxes::default());
    assert_eq!(call(read, vec![1, BUFFER, 4]), 2);
    let history = memory.lock().expect("history").clone();
    assert_eq!(history[..DATA], held);
    assert_eq!(history[DATA + 5], 128);
    assert_eq!(call(state, vec![1, BUFFER]), 0);
    let released = memory.lock().expect("released")[..DATA].to_vec();
    assert_eq!(released, history[DATA..2 * DATA]);
    assert_eq!(call(read, vec![1, BUFFER, 0]), 0x8092_0001);
    assert_eq!(call(state, vec![2, BUFFER]), 0x8092_0003);
    input.set_axes(PadAxes {
        left: (128, 255),
        ..PadAxes::default()
    });
    let args = support::QueryArgs {
        integers: vec![1, BUFFER + 4 * DATA as u64],
        memory,
    };
    let result = registry.call(os::Call {
        backend: os::Backend::Lift,
        thread: 1,
        module: LIBRARY,
        nid: state,
        caller: 0x4000,
        args: &args,
    });
    let error = result.expect_err("out of range write");
    assert!(error.detail.contains("outside fixture"), "{error}");
}
