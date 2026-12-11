//! Per-session cancellation. Ordinary deadlines still expire normally; only teardown cancels.
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::{LIFECYCLE_STOP, RegistryError};

const WAIT_SLICE: Duration = Duration::from_millis(50);
const SLEEP_SLICE: Duration = Duration::from_secs(3600);

#[derive(Default)]
pub(crate) struct Lifecycle {
    stopped: Mutex<bool>,
    wake: Condvar,
}

impl Lifecycle {
    pub(crate) fn stop(&self) {
        *self.stopped.lock().unwrap_or_else(|lock| lock.into_inner()) = true;
        self.wake.notify_all();
    }

    /// Whether the session's teardown has begun.
    pub(crate) fn stopped(&self) -> bool {
        *self.stopped.lock().unwrap_or_else(|lock| lock.into_inner())
    }

    fn check(stopped: bool, name: &str) -> Result<(), RegistryError> {
        if stopped {
            Err(RegistryError::new(
                LIFECYCLE_STOP,
                name,
                "session ended while waiting",
            ))
        } else {
            Ok(())
        }
    }

    pub(crate) fn check_running(&self, name: &str) -> Result<(), RegistryError> {
        Self::check(
            *self.stopped.lock().unwrap_or_else(|lock| lock.into_inner()),
            name,
        )
    }

    pub(crate) fn sleep(&self, duration: Duration, name: &str) -> Result<(), RegistryError> {
        let start = Instant::now();
        let mut stopped = self.stopped.lock().unwrap_or_else(|lock| lock.into_inner());
        loop {
            Self::check(*stopped, name)?;
            let left = duration.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Ok(());
            }
            // Limit the OS timeout even for a valid timespec too large for Instant addition.
            stopped = self
                .wake
                .wait_timeout(stopped, left.min(SLEEP_SLICE))
                .unwrap_or_else(|lock| lock.into_inner())
                .0;
        }
    }

    /// Foreign condition variables retain their own lock and predicate. Polling cancellation
    /// bounds a missed notification without registering a callback that could invert lock order.
    pub(crate) fn wait<'a, T>(
        &self,
        wake: &Condvar,
        guard: MutexGuard<'a, T>,
        left: Option<Duration>,
        name: &'static str,
    ) -> Result<MutexGuard<'a, T>, RegistryError> {
        self.check_running(name)?;
        let duration = left.map_or(WAIT_SLICE, |left| left.min(WAIT_SLICE));
        let guard = wake
            .wait_timeout(guard, duration)
            .map_err(|_| RegistryError::new(name, "state", "wait lock poisoned"))?
            .0;
        self.check_running(name)?;
        Ok(guard)
    }
}
