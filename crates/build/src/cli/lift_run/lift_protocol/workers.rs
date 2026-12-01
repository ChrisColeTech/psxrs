//! The threads that answer the guest's import calls. A call may block for as long as the guest
//! likes (a condition wait, a join), so each needs a thread of its own while it runs; but a
//! thread per call, created for it and kept until the run's end, made every import cost a
//! thread creation in the one loop that reads requests, and left one handle per call behind
//! (Neptunia x SK: about 3,000 imports a second in all, and a start-up job of some 20,000
//! allocations that did not finish in five minutes). Here a thread that has answered a call
//! waits for the next one, and a new thread is made only when none is waiting.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often `leave` looks whether the threads have ended.
const LEAVE_POLL: Duration = Duration::from_millis(10);

pub(super) type Job = Box<dyn FnOnce() + Send>;

pub(super) struct Workers {
    jobs: Sender<Job>,
    queue: Arc<Mutex<Receiver<Job>>>,
    /// Threads that have promised to take one more job and have not been given it yet.
    waiting: Arc<AtomicUsize>,
    threads: Vec<JoinHandle<()>>,
}

impl Workers {
    pub fn new() -> Self {
        let (jobs, queue) = channel();
        Self {
            jobs,
            queue: Arc::new(Mutex::new(queue)),
            waiting: Arc::new(AtomicUsize::new(0)),
            threads: Vec::new(),
        }
    }

    /// How many threads were ever made.
    #[cfg(test)]
    pub fn threads(&self) -> usize {
        self.threads.len()
    }

    /// Runs `job` now: on a waiting thread when there is one, else on a new thread. A job is
    /// never queued behind a running one.
    pub fn run(&mut self, job: Job) -> Result<(), String> {
        let claim = |count: usize| count.checked_sub(1);
        let claimed = self
            .waiting
            .try_update(Ordering::SeqCst, Ordering::SeqCst, claim);
        if claimed.is_ok() {
            return self.jobs.send(job).map_err(|error| error.to_string());
        }
        let (queue, waiting) = (Arc::clone(&self.queue), Arc::clone(&self.waiting));
        let thread = std::thread::Builder::new()
            .name("lift-import".to_owned())
            .spawn(move || {
                job();
                loop {
                    waiting.fetch_add(1, Ordering::SeqCst);
                    let next = queue.lock().map(|queue| queue.recv());
                    match next {
                        Ok(Ok(job)) => job(),
                        _ => break,
                    }
                }
            })
            .map_err(|error| format!("lift import thread: {error}"))?;
        self.threads.push(thread);
        Ok(())
    }

    /// Lets the waiting threads go and gives the others until `limit` to end. One still running
    /// then (a guest's long sleep) is left to the process's end, so it cannot hold up the report
    /// of a failed run.
    pub fn leave(self, limit: Duration) {
        drop(self.jobs);
        let end = Instant::now() + limit;
        while Instant::now() < end && !self.threads.iter().all(JoinHandle::is_finished) {
            std::thread::sleep(LEAVE_POLL);
        }
    }

    /// Lets the waiting threads go and waits for every thread to end.
    pub fn finish(self) -> Result<(), String> {
        drop(self.jobs);
        for thread in self.threads {
            thread
                .join()
                .map_err(|_| "lift import dispatcher panicked".to_owned())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::Workers;

    /// A thread that has answered a call takes the next one; a call that arrives while every
    /// thread is busy gets a thread of its own at once, however long the others block.
    #[test]
    fn a_free_thread_is_reused_and_a_blocked_one_never_delays_a_call() {
        let mut workers = Workers::new();
        let (done, finished) = channel();
        for value in 0..3 {
            let done = done.clone();
            workers
                .run(Box::new(move || done.send(value).expect("send")))
                .expect("run");
            assert_eq!(finished.recv().expect("answer"), value);
            // The thread says it is waiting again shortly after its job's last statement.
            while workers.waiting.load(std::sync::atomic::Ordering::SeqCst) == 0 {
                std::thread::yield_now();
            }
        }
        assert_eq!(workers.threads(), 1, "three calls in a row use one thread");
        let (release, blocked) = channel::<()>();
        let held = done.clone();
        let wait = move || {
            blocked.recv().expect("release");
            held.send(10).expect("send");
        };
        workers.run(Box::new(wait)).expect("blocked call");
        workers
            .run(Box::new(move || done.send(11).expect("send")))
            .expect("second call");
        assert_eq!(finished.recv().expect("answer"), 11, "not behind the wait");
        assert_eq!(workers.threads(), 2);
        release.send(()).expect("release");
        assert_eq!(finished.recv().expect("answer"), 10);
        workers.finish().expect("finish");
    }

    /// A failed run's end waits for its threads no longer than it is told to.
    #[test]
    fn leaving_does_not_wait_for_a_blocked_thread() {
        let mut workers = Workers::new();
        let (release, blocked) = channel::<()>();
        let wait = move || {
            let _ = blocked.recv();
        };
        workers.run(Box::new(wait)).expect("blocked call");
        let start = std::time::Instant::now();
        workers.leave(std::time::Duration::from_millis(30));
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        drop(release);
    }
}
