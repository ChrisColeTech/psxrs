//! Serialize detachment with in-flight device access; refuse newcomers once close begins.
use crate::{
    constants::present::{CLOSE_ORDER, CLOSED, LOCK_POISONED},
    model::Error,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

pub(super) struct CloseGate<T> {
    closing: AtomicBool,
    value: Mutex<T>,
}

impl<T> CloseGate<T> {
    pub fn new(value: T) -> Self {
        Self {
            closing: AtomicBool::new(false),
            value: Mutex::new(value),
        }
    }

    pub fn enter(&self) -> Result<MutexGuard<'_, T>, Error> {
        self.enter_after_check(|| {})
    }

    fn enter_after_check(&self, before_lock: impl FnOnce()) -> Result<MutexGuard<'_, T>, Error> {
        self.check()?;
        before_lock();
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
    pub fn retained_within(&self, patience: std::time::Duration) -> Option<MutexGuard<'_, T>> {
        let start = std::time::Instant::now();
        loop {
            match self.value.try_lock() {
                Ok(value) => return Some(value),
                Err(std::sync::TryLockError::Poisoned(_)) => return None,
                Err(std::sync::TryLockError::WouldBlock) if start.elapsed() >= patience => {
                    return None;
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
        }
    }

    pub fn close(&self, detach: impl FnOnce(&mut T) -> Result<(), Error>) -> Result<(), Error> {
        self.closing.store(true, Ordering::Release);
        note("presentation stop: new device access refused; draining the current user");
        let detached = self.retained().and_then(|mut value| detach(&mut value));
        match &detached {
            Ok(()) => note("presentation detached: swapchain retired, surface destroyed"),
            Err(error) => note(&format!("presentation detach failed: {error}")),
        }
        detached
    }
}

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
