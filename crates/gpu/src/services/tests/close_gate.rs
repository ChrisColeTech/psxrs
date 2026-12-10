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

#[test]
fn racing_entry_cancels_at_the_hle_boundary_without_accepting_a_frame() {
    let shown = crate::services::shown::Shown::default();
    let gate = Arc::new(CloseGate::new(shown.clone()));
    let active = gate.retained().unwrap();
    let (checked, initial_check) = mpsc::channel();
    let (done, result) = mpsc::channel();
    let entering = {
        let gate = gate.clone();
        std::thread::spawn(move || {
            let result = gate
                .enter_after_check(|| checked.send(()).unwrap())
                .map(|shown| shown.add())
                .map_err(|error| error.into_registry("present"));
            done.send(result).unwrap();
        })
    };
    initial_check.recv_timeout(Duration::from_secs(2)).unwrap();
    // Close starts after entry's first check but before it acquires the resource lock.
    let closing = {
        let gate = gate.clone();
        std::thread::spawn(move || gate.close(|_| Ok(())).unwrap())
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while !gate.closing.load(Ordering::Acquire) {
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    drop(active);
    let error = result
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .unwrap_err();
    assert_eq!(error.kind, os::LIFECYCLE_STOP);
    entering.join().unwrap();
    closing.join().unwrap();
    assert_eq!(shown.count(), 0);
}

#[test]
fn poisoned_lock_is_a_fault_even_when_close_was_requested() {
    let gate = Arc::new(CloseGate::new(()));
    let poison = gate.clone();
    assert!(
        std::thread::spawn(move || {
            let _held = poison.enter().unwrap();
            panic!("injected lock poison");
        })
        .join()
        .is_err()
    );
    assert!(matches!(gate.close(|_| Ok(())), Err(Error::Driver(_))));
    let error = gate.enter().unwrap_err().into_registry("present");
    assert_eq!(error.kind, crate::constants::HOST);
    assert!(error.detail.contains(LOCK_POISONED));
}

#[test]
fn running_vulkan_errors_keep_their_operation_and_code_at_the_hle_boundary() {
    for code in [-1000000000, -4] {
        let gate = CloseGate::new(());
        let running = gate.enter().and(Err::<(), _>(Error::Vulkan {
            operation: "surface capability query",
            code,
        }));
        gate.close(|_| Ok(())).unwrap();
        // Later close must not reclassify an error from a call already running.
        let error = running.unwrap_err().into_registry("present");
        assert_eq!(error.kind, crate::constants::HOST);
        assert!(error.detail.contains("surface capability query"));
        assert!(error.detail.contains(&code.to_string()));
    }
}

/// Submissions that take the value back to back (each 5 ms, let go for no time between) still
/// let a waiting capture in, well inside its patience.
#[test]
fn back_to_back_entries_stand_aside_for_a_waiting_capture() {
    let gate = Arc::new(CloseGate::new(0u64));
    let stop = Arc::new(AtomicBool::new(false));
    let busy = {
        let (gate, stop) = (gate.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Acquire) {
                let mut held = gate.enter().unwrap();
                *held += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
        })
    };
    while *gate.retained().unwrap() == 0 {
        std::thread::yield_now();
    }
    for _ in 0..20 {
        let start = std::time::Instant::now();
        let got = gate.retained_within(Duration::from_secs(1));
        assert!(got.is_some(), "the capture was starved");
        drop(got);
        assert!(start.elapsed() < Duration::from_millis(200));
    }
    stop.store(true, Ordering::Release);
    busy.join().unwrap();
}

/// A capture waits a while for a submission that holds the value, then goes without it.
#[test]
fn a_held_value_is_given_up_after_the_patience() {
    let gate = CloseGate::new(1);
    let held = gate.enter().unwrap();
    let patience = Duration::from_millis(20);
    let start = std::time::Instant::now();
    assert!(gate.retained_within(patience).is_none());
    assert!(start.elapsed() >= patience);
    drop(held);
    assert_eq!(gate.retained_within(patience).as_deref(), Some(&1));
}
