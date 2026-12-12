//! A mutex as the host holds it, and the one unlock a refused relock leaves over.
//!
//! A title may take a mutex it already holds without looking at the answer, in a function
//! called from inside the lock: the relock is EDEADLK on an error-checking or adaptive mutex,
//! the inner function's unlock frees the mutex, and the outer one's unlock is then EPERM. The
//! console answers the same three calls the same way: `scePthreadMutexInit` with no attribute
//! makes an error-checking mutex, its owner's relock is EDEADLK, and an unlock by a thread
//! that does not hold it is EPERM (FreeBSD libthr, which libkernel's threads are:
//! `PTHREAD_MUTEX_DEFAULT` is `PTHREAD_MUTEX_ERRORCHECK`, `mutex_self_lock`,
//! `mutex_unlock_common`; reference-matched: shadPS4 `core/libraries/kernel/threads/
//! mutex.cpp:41-42,48-52,155-179,289-296`). So that EPERM is the title's own, not a mutex
//! whose owner the host lost (G44), and it is not reported as one. inFAMOUS First Light does
//! it about six times a second from start-up (docs/waves/FAULT-FL.md, fault 1: the function
//! at `0x1402fc010`, called under the lock taken at `0x1402fe179`).

use std::sync::{Arc, Condvar};

/// How many relocks a mutex remembers; a title that answers EDEADLK itself leaves each one.
const RELOCKS_KEPT: usize = 64;

#[derive(Default)]
pub(crate) struct MutexObject {
    pub(crate) kind: u32,
    pub(crate) owner: u64,
    pub(crate) depth: u32,
    /// Where the threads that wait for this mutex sleep. Whoever frees the mutex takes this
    /// under the state lock and notifies it afterwards. A waiter looks at the owner and falls
    /// asleep here in one hold of that lock, so it cannot miss the notification.
    pub(crate) wake: Arc<Condvar>,
    /// The thread of each relock that was answered EDEADLK and whose left-over unlock has not
    /// come yet, oldest first.
    relocks: Vec<u64>,
}

impl MutexObject {
    /// A free mutex of `kind`.
    pub(crate) fn of(kind: u32) -> Self {
        let free = Self::default();
        Self { kind, ..free }
    }

    /// Its owner `thread` locked it again and was answered EDEADLK.
    pub(crate) fn relocked(&mut self, thread: u64) {
        if self.relocks.len() == RELOCKS_KEPT {
            self.relocks.remove(0);
        }
        self.relocks.push(thread);
    }

    /// Whether an unlock by `thread`, which does not hold the mutex, is the one a relock of
    /// its own left over. That relock is then forgotten: the next such unlock is not.
    pub(crate) fn left_over(&mut self, thread: u64) -> bool {
        let found = self.relocks.iter().position(|relock| *relock == thread);
        found.map(|at| self.relocks.remove(at)).is_some()
    }
}

#[cfg(test)]
#[path = "../tests/mutex_object.rs"]
mod tests;
