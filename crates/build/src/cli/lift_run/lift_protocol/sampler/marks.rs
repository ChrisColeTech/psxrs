//! Which import each guest thread is in, as the host sees it: from the moment its request is read
//! until it is answered. A sample taken then is HLE time, under that import and its call site.
//! Kept only once the sampler has started (`enable`); a default run touches nothing here.

use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use crate::constants::sample as words;

/// An import call: the host's index of the import, and its guest call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Mark {
    pub index: usize,
    pub caller: u64,
}

static MARKS: OnceLock<Vec<Mutex<Option<Mark>>>> = OnceLock::new();

/// Starts keeping marks.
#[cfg(windows)]
pub(crate) fn enable() {
    MARKS.get_or_init(|| {
        (0..words::GUEST_THREADS)
            .map(|_| Mutex::new(None))
            .collect()
    });
}

fn slot(thread: u64) -> Option<&'static Mutex<Option<Mark>>> {
    MARKS.get()?.get(usize::try_from(thread).ok()?)
}

fn set(thread: u64, mark: Option<Mark>) {
    if let Some(Ok(mut held)) = slot(thread).map(Mutex::lock) {
        *held = mark;
    }
}

/// Guest `thread` has called import `index` from `caller`.
pub(crate) fn enter(thread: u64, index: usize, caller: u64) {
    set(thread, Some(Mark { index, caller }));
}

/// Guest `thread`'s import has been answered.
pub(crate) fn leave(thread: u64) {
    set(thread, None);
}

#[cfg(windows)]
pub(crate) fn current(thread: u64) -> Option<Mark> {
    slot(thread)?.lock().ok().and_then(|held| *held)
}
