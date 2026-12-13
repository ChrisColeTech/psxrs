use super::*;
use crate::{Args, Backend, BoundCall, PadButton, Registry, RegistryError, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Read(Mutex<Vec<Vec<u8>>>);

impl Args for Read {
    fn integer(&self, index: usize) -> Option<u64> {
        [1, 0x1000, 64].get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn write_memory(&self, _: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.0.lock().unwrap().push(bytes.to_vec());
        Ok(())
    }
}

#[test]
fn save_dialog_neutralizes_current_and_history_without_disconnecting() {
    let pad = Arc::new(PadInput::default());
    let mut registry = Registry::default();
    crate::register_pad(&mut registry, pad.clone()).unwrap();
    let out = Read::default();
    let invoke = |nid| {
        registry
            .call_bound(
                &registry.bind("libScePad", nid),
                BoundCall {
                    backend: Backend::Lift,
                    thread: 1,
                    caller: 0,
                    args: &out,
                },
            )
            .unwrap()
    };
    assert_eq!(invoke("hv1luiJrqQM"), Value::Integer(0));
    // Standard port type.
    struct Port;
    impl Args for Port {
        fn integer(&self, _: usize) -> Option<u64> {
            Some(0)
        }
        fn xmm(&self, _: usize) -> Option<u128> {
            None
        }
        fn stack(&self, _: usize) -> Option<u64> {
            None
        }
    }
    let handle = registry
        .call_bound(
            &registry.bind("libScePad", "xk0AcarP3V4"),
            BoundCall {
                backend: Backend::Lift,
                thread: 1,
                caller: 0,
                args: &Port,
            },
        )
        .unwrap();
    assert_eq!(handle, Value::Integer(1));
    pad.set_connected(true);
    let axes = PadAxes {
        left: (120, 0),
        r2: 200,
        ..Default::default()
    };
    pad.set_axes(axes);
    pad.set_button(PadButton::Cross, true);
    pad.set_touch(Some((40, 50)));
    assert!(pad.enable_save_choices());
    assert!(pad.open_choice(true));
    let neutral = || {
        let n = invoke("q1cHNfGycLI");
        assert_eq!(invoke("YndgXqQVV7c"), Value::Integer(0));
        let mut samples = out.0.lock().unwrap();
        assert_eq!(n, Value::Integer((samples.len() - 1) as u64));
        for sample in samples.drain(..) {
            assert_eq!(&sample[..10], &[0, 0, 0, 0, 128, 128, 128, 128, 0, 0]);
            assert_eq!(sample[52], 0);
            assert_eq!(sample[76], 1);
        }
    };
    neutral();
    pad.set_button(PadButton::Cross, false);
    pad.set_button(PadButton::Circle, true);
    pad.set_motion([1.; 3], [2.; 3]);
    assert_eq!(pad.sample().motion, Default::default());
    neutral();
    let (id, _) = pad.save_choice().unwrap();
    assert!(pad.answer_save_choice(id, None));
    pad.set_button(PadButton::Circle, true);
    pad.set_axes(axes);
    pad.set_touch(Some((70, 70)));
    neutral();
    pad.set_button(PadButton::Circle, false);
    pad.set_axes(Default::default());
    pad.set_touch(None);
    neutral();
    pad.set_button(PadButton::Circle, true);
    pad.set_axes(axes);
    pad.set_touch(Some((80, 80)));
    assert_eq!(pad.sample().buttons, PadButton::Circle as u32);
    assert_eq!(pad.sample().axes, axes);
    assert!(pad.sample().touch.is_some());
}

#[test]
fn save_dialog_one_winner_and_shutdown_invalidates_even_without_back() {
    let pad = PadInput::default();
    assert!(!pad.open_choice(true));
    assert!(pad.enable_save_choices());
    assert!(pad.open_choice(false));
    let (id, _) = pad.save_choice().unwrap();
    assert!(!pad.answer_save_choice(id, None));
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let race = || {
            barrier.wait();
            pad.answer_save_choice(id, Some(0))
        };
        let first = scope.spawn(race);
        assert_ne!(race(), first.join().unwrap());
    });
    assert_eq!(pad.choice_state(), Some((false, Some(true))));
    assert!(pad.open_choice(false));
    let (new, _) = pad.save_choice().unwrap();
    assert!(!pad.answer_save_choice(id, Some(0)));
    pad.close_save_choices();
    assert!(!pad.answer_save_choice(new, Some(0)));
    assert!(pad.choice_state().is_none());
    assert!(!pad.open_choice(true));
}
