//! The host's waits for submissions the submit thread holds (`command_joined.rs`). The thread
//! holds what is reserved while the device still runs what it was given, to join it with what
//! is reserved next; a thread that waits for a held one, or for every reserved one to be
//! submitted (`Queue::settled`), counts itself here first, and while any does the thread holds
//! nothing. So no wait is for a submission that nothing will make.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

type Wake = Box<dyn Fn() + Send + Sync>;

static WAITERS: AtomicUsize = AtomicUsize::new(0);
static WAKE: OnceLock<Wake> = OnceLock::new();

/// How `waiting` wakes the submit thread; set once, when it starts.
pub(super) fn wake_with(wake: Wake) {
    let _ = WAKE.set(wake);
}

/// Whether a thread waits for a held submission: then none is held.
pub(super) fn waited() -> bool {
    WAITERS.load(Ordering::SeqCst) > 0
}

/// Counts the calling thread as waiting until the answer is dropped, and wakes the submit
/// thread, which then sends what it holds. No lock is taken.
pub(crate) fn waiting() -> Waiting {
    WAITERS.fetch_add(1, Ordering::SeqCst);
    if let Some(wake) = WAKE.get() {
        wake();
    }
    Waiting(())
}

/// A thread's wait, counted until dropped.
pub(crate) struct Waiting(());

impl Drop for Waiting {
    fn drop(&mut self) {
        WAITERS.fetch_sub(1, Ordering::SeqCst);
    }
}
