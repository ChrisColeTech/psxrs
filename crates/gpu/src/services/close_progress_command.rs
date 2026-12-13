//! The selected outer queue only. Every word is independent, never a completion proof.
use super::{Arc, CommandThread, NAME, RegistryError};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

type Words = Arc<[AtomicU64; 4]>;

#[derive(Default)]
pub(super) struct Activity(Option<Words>);

#[repr(u8)]
pub(super) enum At {
    Job = 1,
    Returned,
    Idle,
    IdleReturned,
    Failure,
    Between,
}

#[repr(u8)]
enum Stop {
    Entry,
    Locked,
    Disposing,
    Disposed,
    QueuePoison,
    OnWorker,
    TakingHandle,
    Joining,
    Joined,
    Panic,
    NoHandle,
}

pub(super) struct Active<'a> {
    activity: &'a Activity,
    tag: u64,
}

impl Activity {
    #[inline]
    pub(super) fn queued(&self, serial: u64) {
        if let Some(words) = &self.0 {
            words[0].store(serial, Relaxed);
        }
    }

    #[inline]
    pub(super) fn start(&self, serial: u64, frame: bool) -> Active<'_> {
        let mut active = Active {
            activity: self,
            // The all-ones serial is reserved for saturation; never wrap to a new identity.
            tag: (serial.min(u64::MAX >> 8) << 8) | (u64::from(frame) << 4),
        };
        active.at(At::Job);
        active
    }

    fn stop(&self, stage: Stop) {
        if let Some(words) = &self.0 {
            words[3].fetch_or(1 << stage as u8, Relaxed);
        }
    }
}

impl Active<'_> {
    #[inline]
    pub(super) fn at(&mut self, stage: At) {
        if let Some(words) = &self.activity.0 {
            if matches!(stage, At::Idle) {
                self.tag |= 1 << 5;
            }
            words[1].store(self.tag | stage as u64, Relaxed);
        }
    }

    // Separate from Queue::ended, which includes jobs discarded during stop or failure.
    #[inline]
    pub(super) fn complete(&mut self, failed: bool) {
        if let Some(words) = &self.activity.0 {
            self.tag |= u64::from(failed) << 6;
            words[2].store(self.tag, Relaxed);
        }
    }
}

impl CommandThread {
    /// Opt-in outer queue telemetry: queued, active, returned and cumulative stop markers.
    /// The observer owns scalars only, never the thread or its jobs.
    pub fn with_close_progress(words: Words) -> Result<Self, RegistryError> {
        Self::start(NAME, Activity(Some(words)))
    }

    /// Takes no more jobs, drops the queued ones, and waits for the running one to end.
    pub fn stop(&self) {
        let mark = |stage| self.shared.activity.stop(stage);
        mark(Stop::Entry);
        if let Ok(mut queue) = self.shared.lock() {
            mark(Stop::Locked);
            queue.stopped = true;
            let jobs = queue.discard();
            self.shared.work.notify_all();
            self.shared.progress.notify_all();
            drop(queue);
            mark(Stop::Disposing);
            drop(jobs);
            mark(Stop::Disposed);
        } else {
            mark(Stop::QueuePoison);
        }
        if self.on_thread() {
            mark(Stop::OnWorker);
            return;
        }
        mark(Stop::TakingHandle);
        let worker = self.worker.lock().ok().and_then(|mut worker| worker.take());
        if let Some(worker) = worker {
            mark(Stop::Joining);
            if worker.join().is_err() {
                mark(Stop::Panic);
                eprintln!("{NAME}: command worker panicked");
            } else {
                mark(Stop::Joined);
            }
        } else {
            mark(Stop::NoHandle);
        }
    }
}

#[cfg(test)]
#[path = "tests/close_progress_command.rs"]
mod tests;
