use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::{LOOK, Marked, Passed, marks};
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use crate::services::flushes::Flush;

#[derive(Default)]
struct Flag(AtomicBool);

impl Passed for Flag {
    fn passed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// A batch's fence: done when set, failed when `failed`.
#[derive(Default)]
struct Batch {
    done: AtomicBool,
    failed: bool,
}

impl Completion for Batch {
    fn wait(&self, _: u64) -> Result<(), Error> {
        while !self.done.load(Ordering::Acquire) {
            std::thread::yield_now();
        }
        match self.failed {
            true => Err(Error::Driver("failed".into())),
            false => Ok(()),
        }
    }

    fn is_done(&self, _: u64) -> bool {
        self.done.load(Ordering::Acquire)
    }
}

#[test]
fn only_a_label_batch_on_a_device_that_lands_by_event_is_marked() {
    assert!(marks(true, Flush::EndOfPipe));
    assert!(marks(true, Flush::EndOfShader));
    for why in [Flush::Full, Flush::LiveRead, Flush::BufferEnd, Flush::Wait] {
        assert!(!marks(true, why), "{why:?}");
    }
    // The other form: every proof is the fence's, as before.
    for why in [Flush::EndOfPipe, Flush::EndOfShader, Flush::Full] {
        assert!(!marks(false, why), "{why:?}");
    }
}

#[test]
fn a_label_is_done_once_the_device_passed_its_event_before_the_fence() {
    let (event, batch) = (Arc::new(Flag::default()), Arc::new(Batch::default()));
    let proof = Marked::proof(event.clone(), Done::new(batch.clone(), 1));
    assert!(!proof.is_done());
    event.0.store(true, Ordering::Release);
    assert!(proof.is_done());
    assert!(proof.wait().is_ok());
    // The fence is still unsignalled: the slot (and the event) is not retired by this.
    assert!(!batch.done.load(Ordering::Acquire));
    assert_eq!(proof.look(), Some(LOOK));
}

#[test]
fn a_wait_returns_as_the_event_is_set_from_another_thread() {
    let (event, batch) = (Arc::new(Flag::default()), Arc::new(Batch::default()));
    let proof = Marked::proof(event.clone(), Done::new(batch, 1));
    let setter = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(5));
        event.0.store(true, Ordering::Release);
    });
    assert!(proof.wait().is_ok());
    assert!(setter.join().is_ok());
}

#[test]
fn a_reset_event_leaves_the_proof_to_its_fence() {
    // Its slot was retired (the fence is done) and the event reset for the next batch: the
    // proof stays done, and a failed batch is still reported.
    let event = Arc::new(Flag::default());
    let batch = Arc::new(Batch {
        done: AtomicBool::new(true),
        failed: false,
    });
    let proof = Marked::proof(event.clone(), Done::new(batch, 1));
    assert!(proof.is_done() && proof.wait().is_ok());
    let failed = Arc::new(Batch {
        done: AtomicBool::new(true),
        failed: true,
    });
    let proof = Marked::proof(event, Done::new(failed, 1));
    assert!(proof.is_done());
    assert!(proof.wait().is_err());
}

#[test]
fn a_proof_joined_after_earlier_runs_keeps_the_events_look() {
    let (event, batch) = (Arc::new(Flag::default()), Arc::new(Batch::default()));
    let marked = Marked::proof(event, Done::new(batch.clone(), 1));
    let runs = Done::new(batch.clone(), 2);
    assert_eq!(marked.clone().after(runs.clone()).look(), Some(LOOK));
    assert_eq!(runs.after(Done::new(batch, 3)).look(), None);
}
