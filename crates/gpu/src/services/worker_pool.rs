//! Threads that run jobs off the command thread: building pipelines ahead of their draws and
//! at boot. A job a draw is waiting for goes before boot work. Dropping the pool drops the
//! jobs not yet started and waits for those running.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

type Job = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Queues {
    soon: VecDeque<Job>,
    later: VecDeque<Job>,
    closing: bool,
}

#[derive(Default)]
struct Shared {
    queues: Mutex<Queues>,
    added: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queues> {
        self.queues.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next job, or `None` once the pool is closing.
    fn next(&self) -> Option<Job> {
        let mut queues = self.lock();
        loop {
            if queues.closing {
                return None;
            }
            if let Some(job) = queues.soon.pop_front().or_else(|| queues.later.pop_front()) {
                return Some(job);
            }
            queues = self
                .added
                .wait(queues)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

pub(crate) struct WorkerPool {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl WorkerPool {
    /// `count` threads named `name`; fewer when the system refuses one (a pool of none runs
    /// nothing, and its askers build for themselves: `single_flight.rs`).
    pub fn new(count: usize, name: &str) -> Self {
        let shared = Arc::new(Shared::default());
        let mut threads = Vec::with_capacity(count);
        for index in 0..count {
            let shared = Arc::clone(&shared);
            let spawned = std::thread::Builder::new()
                .name(format!("{name}-{index}"))
                .spawn(move || {
                    while let Some(job) = shared.next() {
                        job();
                    }
                });
            match spawned {
                Ok(thread) => threads.push(thread),
                Err(error) => eprintln!("{name}: thread {index} not started: {error}"),
            }
        }
        Self { shared, threads }
    }

    /// Runs `job` on a worker: before every `later` job when `soon`.
    pub fn submit(&self, soon: bool, job: impl FnOnce() + Send + 'static) {
        let mut queues = self.shared.lock();
        match soon {
            true => queues.soon.push_back(Box::new(job)),
            false => queues.later.push_back(Box::new(job)),
        }
        drop(queues);
        self.shared.added.notify_one();
    }

    /// Threads running jobs: none for a pool that runs nothing.
    pub fn threads(&self) -> usize {
        self.threads.len()
    }

    /// Jobs waiting to start.
    pub fn waiting(&self) -> usize {
        let queues = self.shared.lock();
        queues.soon.len() + queues.later.len()
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        let mut queues = self.shared.lock();
        queues.closing = true;
        queues.soon.clear();
        queues.later.clear();
        drop(queues);
        self.shared.added.notify_all();
        // A job may hold the last owner of the pool: that worker ends once its job does.
        let current = std::thread::current().id();
        for thread in self.threads.drain(..) {
            if thread.thread().id() == current {
                continue;
            }
            if thread.join().is_err() {
                eprintln!("a pipeline worker ended by panicking");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/worker_pool.rs"]
mod tests;
