use super::*;
use std::sync::{Arc, mpsc};
use std::time::Duration;

#[test]
fn close_waits_for_current_present_then_detaches_before_destruction() {
    let gate = Arc::new(CloseGate::new(vec!["surface live"]));
    let active = gate.enter().unwrap();
    let (done, completed) = mpsc::channel();
    let worker = {
        let gate = gate.clone();
        std::thread::spawn(move || {
            gate.close(|events| {
                events.push("detached");
                Ok(())
            })
            .unwrap();
            done.send(()).unwrap();
        })
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !gate.closing.load(Ordering::Acquire) {
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert!(gate.enter().is_err(), "new present admitted during close");
    assert!(
        completed.try_recv().is_err(),
        "close passed the active presentation"
    );
    assert_eq!(*active, ["surface live"]);
    drop(active);
    completed.recv_timeout(Duration::from_secs(2)).unwrap();
    worker.join().unwrap();
    gate.retained().unwrap().push("window destroyed");
    assert_eq!(
        *gate.retained().unwrap(),
        ["surface live", "detached", "window destroyed"]
    );
    assert!(
        gate.enter().is_err(),
        "presentation admitted after destruction"
    );
}

#[test]
fn running_errors_and_detachment_failures_are_not_success() {
    let gate = CloseGate::new(0);
    let running: Result<(), Error> = {
        let _present = gate.enter().unwrap();
        Err(Error::Vulkan {
            operation: "surface capability query",
            code: -1000000000,
        })
    };
    assert!(matches!(
        running,
        Err(Error::Vulkan {
            code: -1000000000,
            ..
        })
    ));
    let close = gate.close(|_| Err(Error::Driver("retirement failed".into())));
    assert!(close.is_err());
    assert!(gate.enter().is_err());
}

#[test]
fn retained_frame_survives_close() {
    let gate = CloseGate::new((Some(7), vec![11, 22, 33]));
    gate.close(|state| {
        state.0 = None;
        Ok(())
    })
    .unwrap();
    assert_eq!(*gate.retained().unwrap(), (None, vec![11, 22, 33]));
}
