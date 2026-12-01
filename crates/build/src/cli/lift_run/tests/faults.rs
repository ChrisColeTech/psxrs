use std::sync::mpsc::channel;

use os::RegistryError;

use super::{Faults, Site, is_fault};
use crate::cli::lift_run::lift_protocol::channel::Event;

const SITE: Site = Site {
    caller: 0x1_4084_9e89,
    thread: 74,
    integers: [0; 6],
    stack: [0; 2],
};

fn missing() -> RegistryError {
    RegistryError::new("Unimplemented", "libkernel:nid:name", "none")
}

#[test]
fn a_released_wait_is_not_the_stop() {
    let released = RegistryError::new(os::LIFECYCLE_STOP, "scePthreadCondWait", "released");
    assert!(!is_fault(&released));
    assert!(is_fault(&missing()));
}

/// A failed import asks for the run's end at once. The waits the ending releases do not, and
/// neither does a call that loses its guest because of it.
#[test]
fn only_a_failure_before_the_ending_ends_the_run() {
    let (events, asked) = channel();
    let faults = Faults::new(events);
    let released = RegistryError::new(os::LIFECYCLE_STOP, "scePthreadCondWait", "released");
    faults.record("libkernel", "nid", &SITE, &released);
    assert!(asked.try_recv().is_err(), "a released wait is no fault");

    faults.record("libkernel", "nid", &SITE, &missing());
    let Ok(Event::Fault(reason)) = asked.try_recv() else {
        panic!("the failure did not ask for the run's end");
    };
    assert_eq!(reason, missing().to_string());

    faults.end();
    let lost = RegistryError::new("lift protocol", "read", "lift peer exited");
    faults.record("libkernel", "nid", &SITE, &lost);
    assert!(asked.try_recv().is_err(), "the ending's own error");
}
