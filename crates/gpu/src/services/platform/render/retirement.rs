//! Fail-closed batch ownership. A failed submit is not a completion proof: Commands' best-effort
//! idle wait discards its error. Quarantine the whole renderer on that exceptional path.
use crate::constants::descriptors as words;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use ash::vk;
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Default)]
pub(super) struct Retention(Arc<AtomicBool>);
impl Retention {
    pub fn quarantine(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn check(&self) -> Result<(), Error> {
        if self.0.load(Ordering::Relaxed) {
            Err(Error::Driver(words::QUARANTINED.into()))
        } else {
            Ok(())
        }
    }
}

pub(super) struct Retained<T> {
    value: ManuallyDrop<T>,
    retention: Retention,
    taken: bool,
}
impl<T> Retained<T> {
    pub fn new(value: T, retention: &Retention) -> Self {
        Self {
            value: ManuallyDrop::new(value),
            retention: retention.clone(),
            taken: false,
        }
    }
    pub fn into_inner(mut self) -> Result<T, Error> {
        self.retention.check()?;
        self.taken = true;
        // SAFETY: the value is taken once, and Drop observes taken. No reference escapes self.
        Ok(unsafe { ManuallyDrop::take(&mut self.value) })
    }
}
impl<T> Deref for Retained<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}
impl<T> DerefMut for Retained<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}
impl<T> Drop for Retained<T> {
    fn drop(&mut self) {
        if !self.taken && self.retention.check().is_ok() {
            // SAFETY: this owner is dropping once; no take occurred. Quarantined resources are
            // intentionally retained until process exit, including the device/context owners.
            unsafe { ManuallyDrop::drop(&mut self.value) };
        }
    }
}

/// No commands using these resources can remain executable after this successful discard.
pub(super) fn discard(context: &Context, buffer: vk::CommandBuffer) -> Result<(), Error> {
    // SAFETY: renderer calls this only before any submission or after successful completion;
    // its pool was created with RESET_COMMAND_BUFFER. Pending/uncertain commands never come here.
    unsafe {
        context
            .device
            .reset_command_buffer(buffer, vk::CommandBufferResetFlags::empty())
    }
    .map_err(|error| vk_error(words::DISCARD, error))
}

/// The exact ordering used by the renderer, CPU-tested with resource-drop and event probes.
pub(super) fn retire<T, R>(
    retention: &Retention,
    owned: Retained<T>,
    completed: Result<(), Error>,
    query: impl FnOnce(&T) -> Result<R, Error>,
    discard: impl FnOnce() -> Result<(), Error>,
    release: impl FnOnce(T),
    reset: impl FnOnce() -> Result<(), Error>,
) -> Result<R, Error> {
    if let Err(error) = completed {
        retention.quarantine();
        return Err(error);
    }
    let queried = query(&owned);
    if let Err(error) = discard() {
        retention.quarantine();
        return Err(error);
    }
    release(owned.into_inner()?);
    let reset = reset();
    queried.and_then(|value| reset.map(|()| value))
}

#[cfg(test)]
#[path = "tests/retirement.rs"]
mod tests;
