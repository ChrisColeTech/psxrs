//! The GPU's command thread (docs/12 F1): the guest's submits are queued and return, and one
//! host thread runs them in the order they were submitted. A job may end a frame; the guest
//! is held at its frame boundary only while more frames than it allows are still queued.
//!
//! A call made on the thread itself runs at once: PS5's flip and safe-buffer callbacks run
//! inside a buffer and reach the host again. The first job that fails is kept: it is printed
//! when it happens, every queued job after it is dropped, and the guest's next call answers it,
//! so the run stops where it would have, one call later. A guest that only spins on a label the
//! dropped jobs would have written makes no next call (GTA VI's render thread), so the failure
//! is also told to the run as it happens (`on_failure`).

mod queue;

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{JoinHandle, ThreadId};

use os::RegistryError;
use queue::Queue;

/// What the thread runs.
pub type Job = Box<dyn FnOnce() -> Result<(), RegistryError> + Send>;
/// Told of the first failure as it happens (`on_failure`).
pub type FailureHook = Box<dyn Fn(&RegistryError) + Send + Sync>;

const NAME: &str = "gpu-commands";

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    /// A job was queued, or the thread is to stop.
    work: Condvar,
    /// A job finished, failed, or the thread stopped.
    progress: Condvar,
}

pub struct CommandThread {
    shared: Arc<Shared>,
    worker: Mutex<Option<JoinHandle<()>>>,
    id: ThreadId,
}

fn refused(detail: impl Into<String>) -> RegistryError {
    RegistryError::new(crate::constants::HOST, NAME, detail)
}

impl Shared {
    fn lock(&self) -> Result<MutexGuard<'_, Queue>, RegistryError> {
        self.queue
            .lock()
            .map_err(|_| refused("the queue's lock is poisoned"))
    }

    fn serve(&self) {
        loop {
            let Ok(mut queue) = self.lock() else { return };
            let (job, frame) = loop {
                if queue.stopped {
                    return;
                }
                if let Some(next) = queue.jobs.pop_front() {
                    break next;
                }
                let Ok(waited) = self.work.wait(queue) else {
                    return;
                };
                queue = waited;
            };
            queue.running = true;
            drop(queue);
            let mut done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .unwrap_or_else(|_| Err(refused("a queued job panicked")));
            let Ok(queue) = self.lock() else { return };
            let idle = queue.idle.clone().filter(|_| queue.jobs.is_empty());
            drop(queue);
            if let Some(idle) = idle.filter(|_| done.is_ok()) {
                done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| idle()))
                    .unwrap_or_else(|_| Err(refused("the idle work panicked")));
            }
            let Ok(mut queue) = self.lock() else { return };
            queue.running = false;
            queue.ended += 1;
            queue.frames -= usize::from(frame);
            let told = queue.record(done).zip(queue.hook.clone());
            self.progress.notify_all();
            drop(queue);
            if let Some((error, hook)) = told {
                hook(&error);
            }
        }
    }
}

impl CommandThread {
    pub fn new() -> Result<Self, RegistryError> {
        let shared = Arc::new(Shared::default());
        let serving = Arc::clone(&shared);
        let worker = std::thread::Builder::new()
            .name(NAME.to_owned())
            .spawn(move || serving.serve())
            .map_err(|error| refused(format!("the thread could not start: {error}")))?;
        Ok(Self {
            shared,
            id: worker.thread().id(),
            worker: Mutex::new(Some(worker)),
        })
    }

    /// Whether this is the command thread.
    pub fn on_thread(&self) -> bool {
        self.id == std::thread::current().id()
    }

    /// Sets the hook told of the first failure; told at once if it has happened.
    pub fn on_failure(&self, hook: FailureHook) {
        let Ok(mut queue) = self.shared.lock() else {
            return;
        };
        queue.hook = Some(Arc::from(hook));
        let told = queue.failed.clone().zip(queue.hook.clone());
        drop(queue);
        if let Some((error, hook)) = told {
            hook(&error);
        }
    }

    /// Queues `job`; on the command thread, runs it now.
    pub fn push(&self, job: Job) -> Result<(), RegistryError> {
        self.queue(job, false)
    }

    /// As `push`, for a job that ends a frame.
    pub fn push_frame(&self, job: Job) -> Result<(), RegistryError> {
        self.queue(job, true)
    }

    fn queue(&self, job: Job, frame: bool) -> Result<(), RegistryError> {
        if self.on_thread() {
            return job();
        }
        let mut queue = self.shared.lock()?;
        queue.answer()?;
        queue.jobs.push_back((job, frame));
        queue.queued += 1;
        queue.frames += usize::from(frame);
        self.shared.work.notify_one();
        Ok(())
    }

    /// Waits while more than `ahead` frames are queued or running.
    pub fn wait_ahead(&self, ahead: usize) -> Result<(), RegistryError> {
        self.wait_until(|queue| queue.frames <= ahead)
    }

    /// Waits until every job queued before the call has run. Jobs queued while it waits are not
    /// waited for: a title that keeps submitting would starve a wait for an empty queue.
    pub fn drain(&self) -> Result<(), RegistryError> {
        let before = self.shared.lock()?.queued;
        self.wait_until(|queue| queue.ended >= before)
    }

    fn wait_until(&self, done: impl Fn(&Queue) -> bool) -> Result<(), RegistryError> {
        if self.on_thread() {
            return Ok(());
        }
        let queue = self.shared.lock()?;
        let waiting = |queue: &mut Queue| queue.answer().is_ok() && !done(queue);
        let queue = self.shared.progress.wait_while(queue, waiting);
        queue
            .map_err(|_| refused("the queue's lock is poisoned"))?
            .answer()
    }

    /// Takes no more jobs, drops the queued ones, and waits for the running one to end.
    pub fn stop(&self) {
        if let Ok(mut queue) = self.shared.lock() {
            queue.stopped = true;
            queue.drop_jobs();
            self.shared.work.notify_all();
            self.shared.progress.notify_all();
        }
        if self.on_thread() {
            return;
        }
        let worker = self.worker.lock().ok().and_then(|mut worker| worker.take());
        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }
}

impl Drop for CommandThread {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[path = "tests/command_thread.rs"]
mod tests;
