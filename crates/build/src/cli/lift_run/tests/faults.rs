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

struct NoMemory;
impl os::GuestAccess for NoMemory {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        panic!("late read");
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("late write");
    }
}

#[test]
fn requested_close_cancels_a_late_graphics_hle_call_without_a_guest_fault() {
    let graphics = crate::cli::lift_run::graphics::create(Some(-1));
    graphics.close_window().unwrap();
    let error = os::GraphicsHost::present(&*graphics, None, &NoMemory).unwrap_err();
    assert_eq!(error.kind, os::LIFECYCLE_STOP);
    assert!(!is_fault(&error));
    assert_eq!(graphics.frames_shown(), 0);
    let (events, asked) = channel();
    let faults = Faults::new(events);
    faults.record("libSceVideoOut", "submit-flip", &SITE, &error);
    assert!(
        asked.try_recv().is_err(),
        "requested close became an import failure"
    );
    let running = gpu::Error::Vulkan {
        operation: "surface capability query",
        code: -1000000000,
    }
    .into_registry("present");
    faults.record("libSceVideoOut", "submit-flip", &SITE, &running);
    assert!(
        matches!(asked.try_recv(), Ok(Event::Fault(_))),
        "real Vulkan failure was hidden"
    );
}
