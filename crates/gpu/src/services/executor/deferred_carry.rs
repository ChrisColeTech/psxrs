//! Put-off writes outlive their run (docs/waves/M7.md §28.8): at a buffer's end the draws are
//! sent, not waited for, and the end-of-pipe writes whose batches are done land; the rest are
//! carried to the next run, or land when the command thread has nothing else to do
//! (`Executor::land`). Each raises its interrupt as it lands, as the console's does when its
//! end of pipe is reached, not when the packet is read.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use os::{GraphicsEvent, GuestAccess};

use super::super::{Executor, memory};
use super::{Ordered, Pending};
use crate::constants::opcodes::END_OF_PIPE_EVENT;
use crate::constants::overlap as words;
use crate::model::Error;

impl<'a> Ordered<'a> {
    #[cfg(test)]
    pub fn new(memory: &'a dyn GuestAccess) -> Self {
        Self::carrying(memory, Pending::new())
    }

    /// With the writes an earlier run left put off, which land first.
    pub fn carrying(memory: &'a dyn GuestAccess, carried: Pending) -> Self {
        Self {
            memory,
            pending: AtomicBool::new(!carried.is_empty()),
            queue: Mutex::new(carried),
            raised: AtomicUsize::new(0),
        }
    }

    /// Writes one put-off write, and counts its interrupt.
    pub(super) fn land_entry(&self, body: &[u32; 5]) -> Result<(), Error> {
        let interrupt =
            memory::end_of_pipe(body, self.memory).map_err(|reason| Error::command(0, reason))?;
        if interrupt {
            self.raised.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

impl Executor {
    /// Keeps what a run's memory left put off for the next run, and raises the interrupts of
    /// the writes it landed.
    pub(in crate::services::executor) fn carry(&mut self, memory: Ordered<'_>) {
        let raised = memory.take_raised();
        let ident = END_OF_PIPE_EVENT;
        self.events.extend(std::iter::repeat_n(
            GraphicsEvent::EndOfPipe { ident },
            raised,
        ));
        self.pending = memory.into_pending();
    }

    /// Lands every write the runs left put off, waiting for their batches, and answers the
    /// interrupts they raise: for a command thread with nothing else to do.
    pub fn land(&mut self, memory: &dyn GuestAccess) -> Result<Vec<GraphicsEvent>, Error> {
        self.land_keeping(memory).map(|()| self.take_events())
    }

    /// As `land`, but the interrupts stay to be taken with the next run's.
    pub fn land_keeping(&mut self, memory: &dyn GuestAccess) -> Result<(), Error> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let ordered = Ordered::carrying(memory, std::mem::take(&mut self.pending));
        let settled = ordered.settle();
        self.carry(ordered);
        settled
    }
}

impl Ordered<'_> {
    /// Lands the writes at the front whose batches are done, waiting for none; stops at the
    /// first that isn't, as a later write never lands before an earlier one.
    pub fn land_done(&self) -> Result<(), Error> {
        let mut queue = self
            .queue
            .lock()
            .map_err(|_| Error::Driver(words::DEFERRED.into()))?;
        while let Some(entry) = queue.front() {
            if entry.done.as_ref().is_some_and(|done| !done.is_done()) {
                break;
            }
            if let Some(done) = &entry.done {
                done.wait()?;
            }
            self.land_entry(&entry.body)?;
            queue.pop_front();
        }
        self.pending.store(!queue.is_empty(), Ordering::Release);
        Ok(())
    }

    /// The writes not landed yet, to carry to the next run.
    pub fn into_pending(self) -> Pending {
        // A poisoned lock still holds every write: none is dropped.
        (self.queue.into_inner()).unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// How many interrupts the writes landed since the last call raise.
    pub fn take_raised(&self) -> usize {
        self.raised.swap(0, Ordering::Relaxed)
    }
}
