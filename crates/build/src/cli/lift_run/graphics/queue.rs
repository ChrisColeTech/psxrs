//! The run's command thread (docs/12 F1): once the os has attached the interrupt sink and the
//! runner the guest memory, PS4 submits and the driver's own packets are queued and return,
//! flips are queued as frame ends, and the guest is held at a flip or `sceGnmSubmitDone`
//! while more than one frame is ahead. Without both, everything runs at the call, as before.
//! A registry made again (a second run in one process) attaches its own memory and sink.

use std::sync::{Arc, Mutex, OnceLock};

use os::{GraphicsEvents, GuestAccess, RegistryError};

use super::close_progress::{Progress, Stage};

/// Frames the guest may be ahead of the command thread.
pub(super) const AHEAD: usize = 1;

/// The guest memory and interrupt sink, as attached so far.
type Attached = (Option<Arc<dyn GuestAccess>>, Option<GraphicsEvents>);

/// The run's own report of a failed queued job (`report_failures`).
pub(crate) type Failures = Arc<dyn Fn(&RegistryError) + Send + Sync>;

#[derive(Default)]
pub(super) struct Queue {
    pub(super) progress: Progress,
    attached: Mutex<Attached>,
    thread: OnceLock<Result<gpu::CommandThread, RegistryError>>,
    failures: Mutex<Option<Failures>>,
}

/// What a queued job needs: the thread, guest memory and the interrupt sink.
pub(super) struct Active<'a> {
    pub thread: &'a gpu::CommandThread,
    pub memory: Arc<dyn GuestAccess>,
    pub events: GraphicsEvents,
}

fn poisoned() -> RegistryError {
    RegistryError::new("gpu", "command queue", "the lock is poisoned")
}

impl Queue {
    pub(super) fn observed() -> Self {
        Self {
            progress: Progress::start(),
            ..Self::default()
        }
    }

    pub fn attach_memory(&self, memory: Arc<dyn GuestAccess>) {
        if let Ok(mut attached) = self.attached.lock() {
            attached.0 = Some(memory);
        }
    }

    pub fn attach_events(&self, events: GraphicsEvents) {
        if let Ok(mut attached) = self.attached.lock() {
            attached.1 = Some(events);
        }
    }

    /// The command thread with what its jobs need, once both are attached; it starts then.
    pub fn active(&self) -> Result<Option<Active<'_>>, RegistryError> {
        let attached = self.attached.lock().map_err(|_| poisoned())?;
        let (Some(memory), Some(events)) = (&attached.0, &attached.1) else {
            return Ok(None);
        };
        let (memory, events) = (Arc::clone(memory), Arc::clone(events));
        drop(attached);
        let thread = self.thread.get_or_init(|| {
            let thread = self.progress.command()?;
            self.hook(&thread);
            Ok(thread)
        });
        let thread = thread.as_ref().map_err(Clone::clone)?;
        Ok(Some(Active {
            thread,
            memory,
            events,
        }))
    }

    /// Tells `failures` of the command thread's first failed job when it fails, so the run ends
    /// there even if the guest makes no further graphics call. A second run replaces it.
    #[cfg(windows)]
    pub fn report_failures(&self, failures: Failures) {
        if let Ok(mut held) = self.failures.lock() {
            *held = Some(failures);
        }
        if let Some(Ok(thread)) = self.thread.get() {
            self.hook(thread);
        }
    }

    fn hook(&self, thread: &gpu::CommandThread) {
        let held = self.failures.lock().ok().and_then(|held| held.clone());
        if let Some(failures) = held {
            thread.on_failure(Box::new(move |error| failures(error)));
        }
    }

    /// The thread, if it was started, and the caller isn't it.
    pub fn other_thread(&self) -> Option<&gpu::CommandThread> {
        let thread = self.thread.get()?.as_ref().ok()?;
        (!thread.on_thread()).then_some(thread)
    }

    /// Takes no more work: queued jobs are dropped, and the running one ends first.
    pub fn stop(&self) {
        self.progress.mark(Stage::QueueStop);
        if let Some(Ok(thread)) = self.thread.get() {
            thread.stop();
        } else {
            self.progress.mark(Stage::NoThread);
        }
        self.progress.mark(Stage::QueueReturned);
    }
}

#[cfg(test)]
#[path = "../tests/graphics_queue.rs"]
mod tests;
