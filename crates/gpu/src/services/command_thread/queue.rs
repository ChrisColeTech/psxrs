//! The command thread's queue: its jobs, its frames, its kept failure, and the counts a drain
//! waits on.

use std::collections::VecDeque;

use os::RegistryError;

use super::{Job, NAME};

type Jobs = VecDeque<(Job, bool)>;

#[derive(Default)]
pub(super) struct Queue {
    pub jobs: Jobs,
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
    /// Run after a job when no other is queued, before that job counts as ended (`on_idle`).
    pub idle: Option<Idle>,
}

/// What the thread does when its queue runs dry.
pub type Idle = std::sync::Arc<dyn Fn() -> Result<(), RegistryError> + Send + Sync>;

/// The run's hook, shared with the call that tells it.
pub type Told = std::sync::Arc<dyn Fn(&RegistryError) + Send + Sync>;

impl super::CommandThread {
    /// Sets the hook told of the first failure; told at once if it has happened.
    pub fn on_failure(&self, hook: super::FailureHook) {
        let Ok(mut queue) = self.shared.lock() else {
            return;
        };
        queue.hook = Some(std::sync::Arc::from(hook));
        let told = queue.failed.clone().zip(queue.hook.clone());
        drop(queue);
        if let Some((error, hook)) = told {
            hook(&error);
        }
    }

    /// Sets what the live thread does when a successful job leaves no other queued, before
    /// that job counts as ended. Stop waits for selected work but never selects more.
    pub fn on_idle(&self, idle: Box<dyn Fn() -> Result<(), RegistryError> + Send + Sync>) {
        if let Ok(mut queue) = self.shared.lock() {
            queue.idle = Some(std::sync::Arc::from(idle));
        }
    }
}

impl Queue {
    /// Selection under the lock commits this callback even if stop wins the next lock.
    pub fn select_idle(&self) -> Option<Idle> {
        self.idle
            .as_ref()
            .filter(|_| !self.stopped && self.jobs.is_empty())
            .cloned()
    }

    /// Count only queued jobs as ended. The worker still owns any running frame.
    /// Return the captures for disposal outside the queue lock.
    pub fn discard(&mut self) -> Jobs {
        self.ended += self.jobs.len() as u64;
        self.frames -= self.jobs.iter().filter(|(_, frame)| *frame).count();
        std::mem::take(&mut self.jobs)
    }

    /// Keep the first error and return its discarded jobs and hook for unlocked handling.
    pub fn record(
        &mut self,
        done: Result<(), RegistryError>,
    ) -> Option<(RegistryError, Jobs, Option<Told>)> {
        let error = done.err().filter(|_| self.failed.is_none())?;
        eprintln!("{NAME}: {error}");
        self.failed = Some(error.clone());
        Some((error, self.discard(), self.hook.clone()))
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
