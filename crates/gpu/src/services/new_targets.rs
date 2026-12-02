//! How many render targets were made, how many of them took another's place, and how long
//! that took, since it was last asked. Each one is filled with zeros and waited for, so this
//! says whether that can matter in a title's frames. For a developer's progress line.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// How many there were, and the time that making them took, zeros included.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NewTargets {
    pub made: u64,
    /// Those of `made` that took the place of one with another shape.
    pub replaced: u64,
    pub time: Duration,
}

struct Totals {
    made: AtomicU64,
    replaced: AtomicU64,
    nanoseconds: AtomicU64,
}

impl Totals {
    const fn new() -> Self {
        Self {
            made: AtomicU64::new(0),
            replaced: AtomicU64::new(0),
            nanoseconds: AtomicU64::new(0),
        }
    }

    fn add(&self, replaces: bool, time: Duration) {
        self.made.fetch_add(1, Ordering::Relaxed);
        self.replaced
            .fetch_add(u64::from(replaces), Ordering::Relaxed);
        self.nanoseconds
            .fetch_add(time.as_nanos() as u64, Ordering::Relaxed);
    }

    fn take(&self) -> NewTargets {
        let take = |count: &AtomicU64| count.swap(0, Ordering::Relaxed);
        NewTargets {
            made: take(&self.made),
            replaced: take(&self.replaced),
            time: Duration::from_nanos(take(&self.nanoseconds)),
        }
    }
}

#[cfg(not(test))]
static TOTALS: Totals = Totals::new();

#[cfg(not(test))]
fn totals<R>(work: impl FnOnce(&Totals) -> R) -> R {
    work(&TOTALS)
}

// Tests run side by side, each on its own thread, and make targets on it: so each test counts
// only its own.
#[cfg(test)]
thread_local! {
    static TOTALS: Totals = const { Totals::new() };
}

#[cfg(test)]
fn totals<R>(work: impl FnOnce(&Totals) -> R) -> R {
    TOTALS.with(work)
}

/// Makes a target with `make`, and counts it when that works.
pub(crate) fn counted<T, E>(replaces: bool, make: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let start = Instant::now();
    let made = make()?;
    totals(|totals| totals.add(replaces, start.elapsed()));
    Ok(made)
}

/// What was made since the last call.
pub fn take_new_targets() -> NewTargets {
    totals(Totals::take)
}

#[cfg(test)]
#[path = "tests/new_targets.rs"]
mod tests;
