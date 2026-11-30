use std::sync::atomic::Ordering;

use super::execution_guest_calls::{GuestCalls, ThreadResult};

impl GuestCalls {
    /// Marks this session's guests as stopping before the shared lifecycle stop
    /// breaks blocked HLE waiters, so late guest-call refusals fail by name.
    pub(crate) fn begin_stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
    }

    /// Joins every outstanding guest worker; called after the lifecycle stop
    /// broke blocked waiters, so no join waits on live guest progress.
    pub(crate) fn shutdown(&self) {
        let handles = self
            .inner
            .threads
            .lock()
            .map(|mut threads| std::mem::take(&mut *threads))
            .unwrap_or_default();
        for (_, entry) in handles {
            join_contained(entry.handle);
        }
    }
}

/// Joins a guest worker while containing the join panic std raises for a
/// worker terminated by the lifecycle-stop trampoline: that worker's refusal
/// was already surfaced to the guest, so a missing result packet is expected.
pub(crate) fn join_contained(
    handle: std::thread::JoinHandle<ThreadResult>,
) -> Option<ThreadResult> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle.join()))
        .ok()
        .and_then(|joined| joined.ok())
}
