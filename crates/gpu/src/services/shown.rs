//! How many of a run's frames reached its window. The presenter counts them; whoever holds a copy
//! reads the count without the presenter's lock, so reading never waits for a present.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::Host;

#[derive(Clone, Debug, Default)]
pub(crate) struct Shown(Arc<AtomicU64>);

impl Shown {
    pub fn add(&self) {
        self.0.fetch_add(1, Ordering::Release);
    }
}

impl Host {
    /// The frames shown in the window: not blank flips, refused ones, or ones that found the
    /// window without any area.
    pub fn frames_shown(&self) -> u64 {
        self.shown.0.load(Ordering::Acquire)
    }
}
