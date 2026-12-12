//! Guest memory lent to threads of the renderer's own for one submission
//! (`docs/waves/FLWIN-BIND.md`, `docs/waves/BIND-FL.md`): the binding threads read a draw's
//! guest memory while the command thread parses on. The executor's memory is a borrow that
//! ends with the submission, so it is held here as a pointer without its lifetime, and used
//! only inside jobs of these threads.
//!
//! A lender has one thread, or two in a pipeline (`staged`): a job's first stage runs on the
//! first thread and hands its result to its second stage on the second, so draws pass both
//! stages in the order they were handed off, and a draw's first stage may run while the draw
//! before it is in its second.
//!
//! **The rule that makes it sound:** every job that holds the memory has ended before the
//! borrow ends. The executor drains the lender at a submission's end, stopped or not
//! (`executor/submission.rs`, `Renderer::reads_done`), and a drain returns only once no job
//! runs on either thread: the first is drained before the second, so every second stage a
//! first stage queued is waited for, and after a failure the queued jobs are dropped unrun.

use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use os::GuestAccess;

use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::phases::{Phase, timed};

/// Jobs that may be queued ahead of a thread before a hand-off to it waits for room.
const AHEAD: usize = 512;

/// The memory, its lifetime taken off.
#[derive(Clone, Copy)]
struct Lent(NonNull<dyn GuestAccess + 'static>);

// SAFETY: a `Lent` is a shared reference to a `GuestAccess`, which is `Send + Sync`, so it may
// go to another thread; it is dereferenced only while the borrow it came from lives (above).
unsafe impl Send for Lent {}

impl Lent {
    /// The memory again.
    ///
    /// SAFETY (the caller's): only inside a job, which ends before the run that lent the
    /// memory does (the module's rule).
    unsafe fn memory<'a>(self) -> &'a dyn GuestAccess {
        // SAFETY: the caller's rule above: the borrow behind the pointer lives.
        unsafe { self.0.as_ref() }
    }
}

/// The threads, first stage first, and how many jobs were handed off since the last drain:
/// shared by every handle that waits for them (`drainer`).
#[derive(Clone)]
pub(crate) struct Drainer {
    threads: Vec<Arc<CommandThread>>,
    queued: Arc<AtomicUsize>,
}

impl Drainer {
    /// Returns once every job handed off has ended on every thread, answering the first that
    /// failed (again at each later drain: a thread runs nothing after it). With none handed
    /// off since the last drain, it returns at once. Only the thread that hands jobs off
    /// drains, so no job is handed off while it waits.
    pub fn drain(&self, why: &'static str) -> Result<(), Error> {
        let queued = self.queued.load(Ordering::Acquire);
        if queued == 0 {
            return Ok(());
        }
        let waited = std::time::Instant::now();
        timed(Phase::BindWaits, || drained(&self.threads))?;
        crate::services::measured::bind_drains::drained(why, queued, waited.elapsed());
        self.queued.store(0, Ordering::Release);
        Ok(())
    }
}

/// The lending threads (`Drainer`): jobs are handed off here.
pub(crate) struct Lender {
    drainer: Drainer,
}

impl Lender {
    /// A lender of one thread (the tests' renderers).
    #[cfg(test)]
    pub fn new(name: &'static str) -> Result<Self, Error> {
        let thread = Arc::new(CommandThread::named(name)?);
        Ok(Self::of(vec![thread]))
    }

    /// A lender of two threads, a job's first stage on `first` and its second on `second`.
    pub fn staged(first: &'static str, second: &'static str) -> Result<Self, Error> {
        let first = Arc::new(CommandThread::named(first)?);
        let second = Arc::new(CommandThread::named(second)?);
        Ok(Self::of(vec![first, second]))
    }

    fn of(threads: Vec<Arc<CommandThread>>) -> Self {
        let queued = Arc::new(AtomicUsize::new(0));
        Self {
            drainer: Drainer { threads, queued },
        }
    }

    /// A handle that waits for the threads, for one that must have them done before it acts
    /// (`Recorder`, `renderer/dispatch_group.rs`).
    pub fn drainer(&self) -> Drainer {
        self.drainer.clone()
    }

    /// Queues `job` to run with `memory` after the jobs before it (on the last thread, once
    /// it has passed the first); waits only while too many are queued. A failed job's error
    /// is the next drain's answer.
    #[cfg(test)]
    pub fn lend(
        &mut self,
        memory: &dyn GuestAccess,
        job: impl FnOnce(&dyn GuestAccess) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        self.lend_staged(memory, |_| Ok(()), move |memory, ()| job(memory))
    }

    /// Queues `first` and then `second` with `memory`: `first` after the first stages before
    /// it, then `second` with its result after the second stages before it. With one thread
    /// both run there, one after the other.
    pub fn lend_staged<T: Send + 'static>(
        &mut self,
        memory: &dyn GuestAccess,
        first: impl FnOnce(&dyn GuestAccess) -> Result<T, Error> + Send + 'static,
        second: impl FnOnce(&dyn GuestAccess, T) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        // SAFETY: only the lifetime changes; the pointer is used only inside the jobs, which
        // end before the borrow does (the module's rule).
        let lent: NonNull<dyn GuestAccess + 'static> = unsafe {
            std::mem::transmute::<NonNull<dyn GuestAccess + '_>, _>(NonNull::from(memory))
        };
        let lent = Lent(lent);
        let next = self.drainer.threads.get(1).cloned();
        let run = move || {
            // SAFETY: the job runs before the run that lent the memory ends (the rule).
            let made = first(unsafe { lent.memory() });
            let made = made.map_err(|error| error.into_registry("bind"))?;
            let then = move || {
                // SAFETY: as above: a drain waits for the second thread after the first.
                let done = second(unsafe { lent.memory() }, made);
                done.map_err(|error| error.into_registry("bind"))
            };
            match &next {
                Some(next) => {
                    next.push_frame(Box::new(then))?;
                    next.wait_ahead(AHEAD)
                }
                None => then(),
            }
        };
        let Drainer { threads, queued } = &self.drainer;
        timed(Phase::HandOffs, || {
            threads[0].push_frame(Box::new(run))?;
            queued.fetch_add(1, Ordering::AcqRel);
            Ok(threads[0].wait_ahead(AHEAD)?)
        })
    }

    /// Returns once every job handed off has ended (`Drainer::drain`).
    pub fn drain(&mut self, why: &'static str) -> Result<(), Error> {
        self.drainer.drain(why)
    }
}

/// Waits for `threads` in order: each first stage queued its second before it ended. Every
/// thread is waited for even after one answers a failure, so nothing still runs.
fn drained(threads: &[Arc<CommandThread>]) -> Result<(), Error> {
    let mut answer = Ok(());
    for thread in threads {
        let done = thread.drain();
        if answer.is_ok() {
            answer = done;
        }
    }
    Ok(answer?)
}

impl Drop for Lender {
    /// Nothing is lent past the renderer: the threads are drained, then stopped.
    fn drop(&mut self) {
        let _ = self.drain("the renderer's end");
        for thread in &self.drainer.threads {
            thread.stop();
        }
    }
}

#[cfg(test)]
#[path = "tests/lent_memory.rs"]
mod tests;
