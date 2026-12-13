//! What a closing window also ends: the run's blocked waits. A title whose main thread waits on
//! an event flag or a semaphore makes no graphics call that could be answered closed (GTA VI
//! waits in `sceKernelWaitEventFlag` while another thread spins on yields), so the close asks
//! the registry for its lifecycle stop: the waits break with `LIFECYCLE_STOP`, the guest's
//! main thread ends, and the run says DONE instead of being ended by its handle. A failed GPU
//! job ends the run the same way it is reported (`report_failures`).

use std::sync::{Arc, Mutex, Weak};

use super::Graphics;

/// The stop a close runs: once, when the window closes, or at once when it is set after that.
pub(super) type Stop = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(super) struct CloseStop {
    /// Whether the window has closed, and the stop to run when it does.
    state: Mutex<(bool, Option<Stop>)>,
}

impl CloseStop {
    fn set(&self, stop: Stop) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        if state.0 {
            drop(state);
            stop();
        } else {
            state.1 = Some(stop);
        }
    }

    pub(super) fn close(&self) {
        let stop = match self.state.lock() {
            Ok(mut state) => {
                state.0 = true;
                state.1.take()
            }
            Err(_) => None,
        };
        if let Some(stop) = stop {
            stop();
        }
    }
}

impl Graphics {
    /// Breaks the run's blocked waits when the window closes (or now, if it has).
    pub fn stop_on_close(&self, stop: Stop) {
        self.close_stop.set(stop);
    }

    /// The run's report of a failed queued GPU job (`queue.rs`).
    #[cfg(windows)]
    pub fn report_failures(&self, failures: super::queue::Failures) {
        self.queue.report_failures(failures);
    }

    /// `stop_on_close` with the registry's lifecycle stop; it holds the registry weakly, so a
    /// run that has ended keeps nothing alive.
    #[cfg(any(not(windows), test))]
    pub fn stop_registry_on_close(&self, registry: &Arc<os::Registry>) {
        self.stop_then(registry, || {});
    }

    #[cfg(windows)]
    pub fn stop_image_on_close(
        &self,
        registry: &Arc<os::Registry>,
        slots: &Arc<crate::services::platform::Slots>,
    ) {
        let slots = Arc::downgrade(slots);
        self.stop_then(registry, move || {
            if let Some(slots) = slots.upgrade() {
                slots.cancel_main();
            }
        });
    }

    fn stop_then(&self, registry: &Arc<os::Registry>, after: impl Fn() + Send + Sync + 'static) {
        let registry: Weak<os::Registry> = Arc::downgrade(registry);
        self.stop_on_close(Box::new(move || {
            if let Some(registry) = registry.upgrade() {
                registry.stop_lifecycle();
                after();
            }
        }));
    }
}
