//! The GPU's command thread (docs/12 F1): the guest's submits are queued and return, and one
//! host thread runs them in the order they were submitted. A job may end a frame; the guest
//! is held at its frame boundary only while more frames than it allows are still queued.
//!
//! A call made on the thread itself runs at once: PS5's flip and safe-buffer callbacks run
//! inside a buffer and reach the host again. The first job that fails is kept: it is printed
//! when it happens, every queued job after it is dropped, and the guest's next call answers it,
//! so the run stops where it would have, one call later.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::{JoinHandle, ThreadId};

use os::RegistryError;

/// What the thread runs.
pub type Job = Box<dyn FnOnce() -> Result<(), RegistryError> + Send>;

const NAME: &str = "gpu-commands";

#[derive(Default)]
struct Queue {
    jobs: VecDeque<(Job, bool)>,
    /// Frame boundaries queued or running.
    frames: usize,
    running: bool,
    stopped: bool,
    failed: Option<RegistryError>,
}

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
    id: OnceLock<ThreadId>,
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
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job))
                .unwrap_or_else(|_| Err(refused("a queued job panicked")));
            let Ok(mut queue) = self.lock() else { return };
            queue.running = false;
            queue.frames -= usize::from(frame);
            if let Err(error) = done
                && queue.failed.is_none()
            {
                eprintln!("{NAME}: {error}");
                queue.failed = Some(error);
                queue.jobs.clear();
                queue.frames = 0;
            }
            self.progress.notify_all();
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
        let id = OnceLock::new();
        let _ = id.set(worker.thread().id());
        Ok(Self {
            shared,
            worker: Mutex::new(Some(worker)),
            id,
        })
    }

    /// Whether this is the command thread.
    pub fn on_thread(&self) -> bool {
        self.id.get() == Some(&std::thread::current().id())
    }

    /// Queues `job`; on the command thread, runs it now.
    pub fn push(&self, job: Job) -> Result<(), RegistryError> {
        self.queue(job, false)
    }

    /// Queues `job`, which ends a frame; on the command thread, runs it now.
    pub fn push_frame(&self, job: Job) -> Result<(), RegistryError> {
        self.queue(job, true)
    }

    fn queue(&self, job: Job, frame: bool) -> Result<(), RegistryError> {
        if self.on_thread() {
            return job();
        }
        let mut queue = self.shared.lock()?;
        answer(&queue)?;
        queue.jobs.push_back((job, frame));
        queue.frames += usize::from(frame);
        self.shared.work.notify_one();
        Ok(())
    }

    /// Waits while more than `ahead` frames are queued or running.
    pub fn wait_ahead(&self, ahead: usize) -> Result<(), RegistryError> {
        self.wait_until(|queue| queue.frames <= ahead)
    }

    /// Waits until every queued job has run.
    pub fn drain(&self) -> Result<(), RegistryError> {
        self.wait_until(|queue| queue.jobs.is_empty() && !queue.running)
    }

    /// The first failure, if a job has failed.
    pub fn failed(&self) -> Result<(), RegistryError> {
        answer(&*self.shared.lock()?)
    }

    fn wait_until(&self, done: impl Fn(&Queue) -> bool) -> Result<(), RegistryError> {
        if self.on_thread() {
            return Ok(());
        }
        let mut queue = self.shared.lock()?;
        loop {
            answer(&queue)?;
            if done(&queue) {
                return Ok(());
            }
            queue = self
                .shared
                .progress
                .wait(queue)
                .map_err(|_| refused("the queue's lock is poisoned"))?;
        }
    }

    /// Takes no more jobs, drops the queued ones, and waits for the running one to end.
    pub fn stop(&self) {
        if let Ok(mut queue) = self.shared.lock() {
            queue.stopped = true;
            queue.jobs.clear();
            queue.frames = 0;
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

/// The kept failure, or the stop, as the guest's call's answer.
fn answer(queue: &Queue) -> Result<(), RegistryError> {
    if let Some(error) = &queue.failed {
        return Err(error.clone());
    }
    if queue.stopped {
        return Err(RegistryError::new(
            os::LIFECYCLE_STOP,
            NAME,
            "the command thread has stopped",
        ));
    }
    Ok(())
}

impl Drop for CommandThread {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
#[path = "tests/command_thread.rs"]
mod tests;
