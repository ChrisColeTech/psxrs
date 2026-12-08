//! The run's failed imports. The worker that gets an import's error prints it and tells the loop
//! that reads the guest's requests, whichever guest thread made the call and whatever main is
//! doing. Before, the error was kept until main's `DONE`, which never came while main waited
//! for the thread that had failed (Neptunia x SK, thread 74, `sceKernelCheckReachability`).

#[cfg(windows)]
use std::sync::mpsc::Sender;
#[cfg(windows)]
use std::sync::{Arc, Mutex};

use os::RegistryError;

#[cfg(windows)]
use super::channel::Event;
#[cfg(windows)]
use super::trace::{self, Site};

#[cfg(windows)]
pub(super) struct Faults {
    events: Sender<Event>,
    /// Whether the run is ending. Its waits are then released with `lifecycle-stop`, and a call
    /// still running may lose its guest; neither is a failure of the game's.
    ending: Mutex<bool>,
}

#[cfg(windows)]
impl Faults {
    pub(super) fn new(events: Sender<Event>) -> Self {
        Self {
            events,
            ending: Mutex::new(false),
        }
    }

    /// Reports a failed import and asks for the run's end, unless it is the run's own ending
    /// that failed it.
    pub(super) fn record(&self, library: &str, nid: &str, site: &Site, error: &RegistryError) {
        // A lock poisoned by a panicking worker must not hide the failure.
        let ending = self.ending.lock().unwrap_or_else(|lock| lock.into_inner());
        if *ending || !is_fault(error) {
            return;
        }
        trace::write(&trace::fault_line(library, nid, site, error));
        // The loop is gone only when the run has already ended with another error.
        let _ = self.events.send(Event::Fault(error.to_string()));
    }

    /// The run is ending: from here on an import's error is a consequence of that.
    pub(super) fn end(&self) {
        *self.ending.lock().unwrap_or_else(|lock| lock.into_inner()) = true;
    }

    /// A failed GPU job: the run's stop, as a failed import is, without waiting for the guest's
    /// next graphics call (it may only spin on a label the dropped jobs would have written).
    pub(super) fn gpu(self: &Arc<Self>) -> Arc<dyn Fn(&RegistryError) + Send + Sync> {
        let faults = Arc::clone(self);
        Arc::new(move |error| {
            let ending = *faults
                .ending
                .lock()
                .unwrap_or_else(|lock| lock.into_inner());
            if !ending && is_fault(error) {
                let _ = faults.events.send(Event::Fault(error.to_string()));
            }
        })
    }

    pub(super) fn transport(&self, detail: String) {
        let _ = self.events.send(Event::Error(detail));
    }
}

/// Whether an import's error is the run's stop. A wait released by the lifecycle stop that ends
/// a run is a consequence of that stop, never the stop itself (session 5: inFAMOUS reported a
/// released `scePthreadCondWait`).
pub(crate) fn is_fault(error: &RegistryError) -> bool {
    error.kind != os::LIFECYCLE_STOP
}

#[cfg(test)]
#[cfg(windows)]
#[path = "../tests/faults.rs"]
mod tests;
