//! Serialize detachment with in-flight device access; refuse newcomers once close begins.
use crate::{
    constants::present::{CLOSE_ORDER, CLOSED, LOCK_POISONED},
    model::Error,
};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long an entry stands aside for a capture that is waiting (see `wanted`).
const STAND_ASIDE: Duration = Duration::from_millis(50);

#[repr(u8)]
pub(super) enum Stage {
    Report,
    Reported,
    GateClosed,
    Draining,
    Acquired,
    Detached,
    DetachError,
    DrainError,
    GateReturned,
    CacheLock,
    Saving,
    Saved,
    NoSave,
    SaveError,
    CacheLockError,
    End,
}

#[derive(Clone, Copy)]
pub(super) struct Progress<'a>(pub Option<&'a AtomicU64>);

impl Progress<'_> {
    pub(super) fn mark(self, stage: Stage) {
        if let Some(bits) = self.0 {
            bits.fetch_or(1 << stage as u8, Ordering::Relaxed);
        }
    }
}

pub(super) struct CloseGate<T> {
    closing: AtomicBool,
    /// Captures waiting in `retained_within`. Submissions take the value back to back and let it
    /// go for microseconds between, so a capture polling for it every millisecond never got it
    /// while the game ran (First Light's level, M7.md §29.2): an entry stands aside while one
    /// waits, up to `STAND_ASIDE`.
    wanted: AtomicUsize,
    value: Mutex<T>,
}

impl<T> CloseGate<T> {
    pub fn new(value: T) -> Self {
        Self {
            closing: AtomicBool::new(false),
            wanted: AtomicUsize::new(0),
            value: Mutex::new(value),
        }
    }

    pub fn enter(&self) -> Result<MutexGuard<'_, T>, Error> {
        self.enter_after_check(|| {})
    }

    fn enter_after_check(&self, before_lock: impl FnOnce()) -> Result<MutexGuard<'_, T>, Error> {
        self.check()?;
        before_lock();
        let start = Instant::now();
        while self.wanted.load(Ordering::Acquire) > 0 && start.elapsed() < STAND_ASIDE {
            std::thread::sleep(Duration::from_millis(1));
        }
        let value = self.retained()?;
        self.check()?;
        Ok(value)
    }

    fn check(&self) -> Result<(), Error> {
        if self.value.is_poisoned() {
            return Err(Error::Driver(LOCK_POISONED.into()));
        }
        if self.closing.load(Ordering::Acquire) {
            return Err(Error::LifecycleStop(CLOSED.into()));
        }
        Ok(())
    }

    /// Capture of the retained last frame remains available after surface detachment.
    pub fn retained(&self) -> Result<MutexGuard<'_, T>, Error> {
        self.value
            .lock()
            .map_err(|_| Error::Driver(LOCK_POISONED.into()))
    }

    /// As `retained`, but `None` while the value stays in use past `patience`: a capture asked
    /// for on the window's thread must not wait out a long submission, which holds it.
    pub fn retained_within(&self, patience: Duration) -> Option<MutexGuard<'_, T>> {
        let start = Instant::now();
        self.wanted.fetch_add(1, Ordering::AcqRel);
        let got = loop {
            match self.value.try_lock() {
                Ok(value) => break Some(value),
                Err(std::sync::TryLockError::Poisoned(_)) => break None,
                Err(std::sync::TryLockError::WouldBlock) if start.elapsed() >= patience => {
                    break None;
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        self.wanted.fetch_sub(1, Ordering::AcqRel);
        got
    }

    #[cfg(test)]
    pub fn close(&self, detach: impl FnOnce(&mut T) -> Result<(), Error>) -> Result<(), Error> {
        self.close_observed(Progress(None), detach)
    }

    pub(super) fn close_observed(
        &self,
        progress: Progress<'_>,
        detach: impl FnOnce(&mut T) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.closing.store(true, Ordering::Release);
        progress.mark(Stage::GateClosed);
        note("presentation stop: new device access refused; draining the current user");
        progress.mark(Stage::Draining);
        let detached = self
            .retained()
            .inspect_err(|_| progress.mark(Stage::DrainError))
            .and_then(|mut value| {
                progress.mark(Stage::Acquired);
                let result = detach(&mut value);
                progress.mark(if result.is_ok() {
                    Stage::Detached
                } else {
                    Stage::DetachError
                });
                result
            });
        match &detached {
            Ok(()) => note("presentation detached: swapchain retired, surface destroyed"),
            Err(error) => note(&format!("presentation detach failed: {error}")),
        }
        detached
    }
}

#[cfg(test)]
#[path = "tests/close_progress_gate.rs"]
mod close_progress;

/// One close-order line on stderr, stamped with wall-clock time so it orders against the
/// front's own close lines (G40). Reports only; never changes or hides an error.
pub(super) fn note(event: &str) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed");
    eprintln!("{CLOSE_ORDER} {:.3} {name}: {event}", now.as_secs_f64());
}

#[cfg(test)]
#[path = "tests/close_gate.rs"]
mod tests;
