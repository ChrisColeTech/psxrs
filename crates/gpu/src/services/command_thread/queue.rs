//! The command thread's queue: its jobs, its frames, its kept failure, and the counts a drain
//! waits on.

use std::collections::VecDeque;

use os::RegistryError;

use super::{Job, NAME};

#[derive(Default)]
pub(super) struct Queue {
    pub jobs: VecDeque<(Job, bool)>,
    /// Frame boundaries queued or running.
    pub frames: usize,
    pub running: bool,
    pub stopped: bool,
    pub failed: Option<RegistryError>,
    /// Jobs queued so far, and those that ran or were dropped: a drain waits for the second to
    /// reach what the first was when it was called.
    pub queued: u64,
    pub ended: u64,
    /// Told of the first failure, outside the lock (`on_failure`).
    pub hook: Option<Told>,
}

/// The run's hook, shared with the call that tells it.
pub type Told = std::sync::Arc<dyn Fn(&RegistryError) + Send + Sync>;

impl Queue {
    /// Drops every queued job, counting each as ended.
    pub fn drop_jobs(&mut self) {
        self.ended += self.jobs.len() as u64;
        self.jobs.clear();
        self.frames = 0;
    }

    /// Keeps a job's error if it is the first, printed, and drops the queued jobs; answers it
    /// then, to be told (`on_failure`).
    pub fn record(&mut self, done: Result<(), RegistryError>) -> Option<RegistryError> {
        let error = done.err().filter(|_| self.failed.is_none())?;
        eprintln!("{NAME}: {error}");
        self.failed = Some(error.clone());
        self.drop_jobs();
        Some(error)
    }

    /// The kept failure, or the stop, as the guest's call's answer.
    pub fn answer(&self) -> Result<(), RegistryError> {
        if let Some(error) = &self.failed {
            return Err(error.clone());
        }
        if self.stopped {
            return Err(RegistryError::new(
                os::LIFECYCLE_STOP,
                NAME,
                "the command thread has stopped",
            ));
        }
        Ok(())
    }
}
