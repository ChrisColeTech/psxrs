//! Serialize detachment with in-flight device access; refuse newcomers once close begins.
use crate::{constants::present::CLOSED, model::Error};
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
        if self.closing.load(Ordering::Acquire) {
            return Err(Error::Driver(CLOSED.into()));
        }
        let value = self.retained()?;
        if self.closing.load(Ordering::Acquire) {
            return Err(Error::Driver(CLOSED.into()));
        }
        Ok(value)
    }

    /// Capture of the retained last frame remains available after surface detachment.
    pub fn retained(&self) -> Result<MutexGuard<'_, T>, Error> {
        self.value.lock().map_err(|_| Error::Driver(CLOSED.into()))
    }

    pub fn close(&self, detach: impl FnOnce(&mut T) -> Result<(), Error>) -> Result<(), Error> {
        self.closing.store(true, Ordering::Release);
        detach(&mut *self.retained()?)
    }
}

#[cfg(test)]
#[path = "tests/close_gate.rs"]
mod tests;
