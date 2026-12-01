//! Who waits on a condition variable, and who of them has been woken. A signal wakes the
//! waiter that has waited longest and a broadcast wakes everyone waiting at that moment: a
//! thread that begins to wait afterwards is not among them. Counting wakes instead (so many
//! waiters may go) let a late waiter take an earlier one's wake: Neptunia x SK's main thread
//! posts a job, broadcasts and waits on the same condition for the result; it took the wakes
//! meant for its two job threads, and all three slept for ever.
//!
//! **A woken thread is not one of the condition's waiters any more,** also while it has not run
//! yet. The wake is the thread's own, so a title may then destroy the condition, and another
//! condition may get its address. reference-matched: shadPS4Plus `kernel/threads/condvar.cpp`
//! (a signal takes the thread out of the sleep queue) and rps5e `pthread/sync.rs:1177-1260`
//! (each waiter has a wake count of its own).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar};

/// One thread's wait, which outlives the condition. It changes only under the state lock.
#[derive(Default)]
pub(crate) struct Waiter(AtomicBool);

impl Waiter {
    /// Whether a signal or a broadcast has reached it.
    pub(crate) fn woken(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
pub(crate) struct ConditionObject {
    /// The longest waiter first.
    waiting: VecDeque<Arc<Waiter>>,
    /// Where its waiters sleep; used as a mutex's is (`MutexObject`).
    pub(crate) wake: Arc<Condvar>,
}

impl ConditionObject {
    /// A thread begins to wait.
    pub(crate) fn enter(&mut self) -> Arc<Waiter> {
        let waiter = Arc::<Waiter>::default();
        self.waiting.push_back(Arc::clone(&waiter));
        waiter
    }

    /// Wakes the longest waiter (`scePthreadCondSignal`), or everyone waiting now.
    pub(crate) fn wake(&mut self, everyone: bool) {
        let count = if everyone { self.waiting.len() } else { 1 };
        for waiter in self.waiting.drain(..count.min(self.waiting.len())) {
            waiter.0.store(true, Ordering::SeqCst);
        }
    }

    /// The waiter stops waiting without having been woken (its deadline passed).
    pub(crate) fn leave(&mut self, waiter: &Arc<Waiter>) {
        self.waiting.retain(|other| !Arc::ptr_eq(other, waiter));
    }

    /// The threads that are blocked on it: the woken ones are not.
    pub(crate) fn waiters(&self) -> usize {
        self.waiting.len()
    }
}
