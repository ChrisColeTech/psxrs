//! Who waits on a condition variable, and who of them has been woken. A signal wakes the
//! waiter that has waited longest and a broadcast wakes everyone waiting at that moment: a
//! thread that begins to wait afterwards is not among them. Counting wakes instead (so many
//! waiters may go) let a late waiter take an earlier one's wake: Neptunia x SK's main thread
//! posts a job, broadcasts and waits on the same condition for the result; it took the wakes
//! meant for its two job threads, and all three slept for ever.

use std::collections::BTreeSet;
use std::sync::{Arc, Condvar};

#[derive(Default)]
pub(crate) struct ConditionObject {
    next: u64,
    waiting: BTreeSet<u64>,
    woken: BTreeSet<u64>,
    /// Where its waiters sleep; used as a mutex's is (`MutexObject`).
    pub(crate) wake: Arc<Condvar>,
}

impl ConditionObject {
    /// A thread begins to wait; the ticket names it in the calls below.
    pub(crate) fn enter(&mut self) -> u64 {
        let ticket = self.next;
        self.next += 1;
        self.waiting.insert(ticket);
        ticket
    }

    /// Wakes the longest waiter (`scePthreadCondSignal`), or everyone waiting now.
    pub(crate) fn wake(&mut self, everyone: bool) {
        if everyone {
            self.woken.append(&mut self.waiting);
        } else if let Some(first) = self.waiting.pop_first() {
            self.woken.insert(first);
        }
    }

    /// Whether the waiter was woken; it is no longer a waiter then.
    pub(crate) fn take(&mut self, ticket: u64) -> bool {
        self.woken.remove(&ticket)
    }

    /// The waiter stops waiting (its deadline passed); true when a wake had reached it.
    pub(crate) fn leave(&mut self, ticket: u64) -> bool {
        self.waiting.remove(&ticket);
        self.woken.remove(&ticket)
    }

    /// Threads inside a wait, woken or not.
    pub(crate) fn waiters(&self) -> usize {
        self.waiting.len() + self.woken.len()
    }
}
