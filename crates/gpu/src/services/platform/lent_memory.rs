//! Guest memory lent to a thread of the renderer's own for one submission
//! (`docs/waves/FLWIN-BIND.md`): the binding thread reads a draw's guest memory while the
//! command thread parses on. The executor's memory is a borrow that ends with the submission,
//! so it is held here as a pointer without its lifetime, and used only inside jobs of this
//! thread.
//!
//! **The rule that makes it sound:** every job that holds the memory has ended before the
//! borrow ends. The executor drains this thread at a submission's end, stopped or not
//! (`executor/submission.rs`, `Renderer::reads_done`), and a drain returns only once no job
//! runs: the running job has ended, and after a failure the queued ones are dropped unrun.

use std::ptr::NonNull;
use std::sync::Arc;

use os::GuestAccess;

use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::phases::{Phase, timed};

/// Jobs that may be queued ahead of the thread before a hand-off waits for room.
const AHEAD: usize = 512;

/// The memory, its lifetime taken off.
#[derive(Clone, Copy)]
struct Lent(NonNull<dyn GuestAccess + 'static>);

// SAFETY: a `Lent` is a shared reference to a `GuestAccess`, which is `Send + Sync`, so it may
// go to another thread; it is dereferenced only while the borrow it came from lives (above).
unsafe impl Send for Lent {}

/// The thread, and how many jobs were handed to it since it was last drained.
pub(crate) struct Lender {
    thread: Arc<CommandThread>,
    queued: usize,
}

impl Lender {
    pub fn new(name: &'static str) -> Result<Self, Error> {
        let thread = Arc::new(CommandThread::named(name)?);
        Ok(Self { thread, queued: 0 })
    }

    /// The thread itself, for a handle that must drain it before it acts (`Recorder`).
    pub fn thread(&self) -> Arc<CommandThread> {
        Arc::clone(&self.thread)
    }

    /// Queues `job` to run on the thread with `memory`, after the jobs before it; waits only
    /// while too many are queued. A failed job's error is the next drain's answer.
    pub fn lend(
        &mut self,
        memory: &dyn GuestAccess,
        job: impl FnOnce(&dyn GuestAccess) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        // SAFETY: only the lifetime changes; the pointer is used only inside the job, which
        // ends before the borrow does (the module's rule).
        let lent: NonNull<dyn GuestAccess + 'static> = unsafe {
            std::mem::transmute::<NonNull<dyn GuestAccess + '_>, _>(NonNull::from(memory))
        };
        let lent = Lent(lent);
        let run = move || {
            let lent = lent;
            // SAFETY: the job runs before the run that lent the memory ends (the module's
            // rule), so the borrow behind the pointer lives.
            let memory = unsafe { lent.0.as_ref() };
            job(memory).map_err(|error| error.into_registry("bind"))
        };
        timed(Phase::HandOffs, || {
            self.thread.push_frame(Box::new(run))?;
            self.queued += 1;
            Ok(self.thread.wait_ahead(AHEAD)?)
        })
    }

    /// Returns once every job handed off has ended, answering the first that failed (again at
    /// each later drain: the thread runs nothing after it). With none handed off since the
    /// last drain, it returns at once.
    pub fn drain(&mut self, why: &'static str) -> Result<(), Error> {
        if self.queued == 0 {
            return Ok(());
        }
        let waited = std::time::Instant::now();
        timed(Phase::BindWaits, || self.thread.drain())?;
        crate::services::measured::bind_drains::drained(why, self.queued, waited.elapsed());
        self.queued = 0;
        Ok(())
    }
}

impl Drop for Lender {
    /// Nothing is lent past the renderer: the thread is drained, then stopped.
    fn drop(&mut self) {
        let _ = self.drain("the renderer's end");
        self.thread.stop();
    }
}

#[cfg(test)]
#[path = "tests/lent_memory.rs"]
mod tests;
