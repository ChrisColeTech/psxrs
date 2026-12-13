//! Put-off writes outlive their run (docs/waves/M7.md §28.8): at a buffer's end the draws are
//! sent, not waited for, and the end-of-pipe writes whose batches are done land; the rest are
//! carried to the next run, or land when the command thread has nothing else to do
//! (`Executor::land`). Each raises its interrupt as it lands, as the console's does when its
//! end of pipe is reached, not when the packet is read.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use os::{GraphicsEvent, GuestAccess};

use super::super::{DeviceWrites, Executor};
use super::{Entry, Ordered, Pending};
use crate::constants::opcodes::END_OF_PIPE_EVENT;
use crate::model::Error;

impl<'a> Ordered<'a> {
    pub(in crate::services::executor) fn wait_release(&self) -> Result<(), Error> {
        if let Some(device) = &self.device
            && let Some(done) = device.release_submitted()?
        {
            done.wait()?;
        }
        Ok(())
    }

    pub(in crate::services::executor) fn before_release(&self, at: u64) -> Result<(), Error> {
        // Even an unrelated older label can fail. Only this command thread can add entries;
        // the lander may remove them. Wait on owned proofs outside the queue lock before
        // settling the remainder in packet order, after the renderer's full finish.
        while self.queue.is_pending() {
            let held = self.queue.entries()?;
            self.queue.check_release()?;
            let Some(front) = held.front() else { break };
            let (serial, proof) = (front.serial, front.done.clone());
            drop(held);
            if let Some(proof) = proof {
                proof.wait()?;
            }
            let mut held = self.queue.entries()?;
            self.queue.check_release()?;
            if let Some(entry) = held.front().filter(|e| e.serial == serial) {
                self.land_entry(entry)?;
                held.pop_front();
                self.queue.changed(&held);
            }
        }
        self.queue.check_release()?;
        // A concurrent watch could consume status during our unlocked fence wait.
        // After full finish no submission may remain, nor any remembered error.
        if let Some(device) = &self.device
            && device.release_submitted()?.is_some()
        {
            return Err(Error::Driver("unfinished release submission".into()));
        }
        self.before(at, 4, true)
            .map_err(|error| Error::Driver(error.to_string()))
    }

    pub(in crate::services::executor) fn deferred_at(
        &self,
        address: u64,
        bytes: u64,
    ) -> &'static str {
        self.queue.snapshot(address, bytes)
    }

    #[cfg(test)]
    pub fn new(memory: &'a dyn GuestAccess) -> Self {
        Self::carrying(memory, Pending::default())
    }

    /// With the writes earlier runs left put off, which land first.
    pub fn carrying(memory: &'a dyn GuestAccess, carried: Pending) -> Self {
        Self {
            memory,
            queue: carried,
            raised: AtomicUsize::new(0),
            device: None,
        }
    }

    /// With the device work in flight that the host's reads and writes wait for (W3).
    pub fn waiting_for(mut self, device: Option<Arc<dyn DeviceWrites>>) -> Self {
        let device = if crate::services::platform::release::enabled() {
            device.map(crate::services::platform::release::observed)
        } else {
            device
        };
        self.queue.waiting_for(device.clone());
        self.device = device;
        self
    }

    /// Returns once the device work in flight lets the host read (or write) the range.
    pub(super) fn device_before(
        &self,
        address: u64,
        length: u64,
        write: bool,
    ) -> Result<(), os::RegistryError> {
        let Some(device) = &self.device else {
            return Ok(());
        };
        let waited = device.before_host(address, length, write);
        waited.map_err(|error| os::RegistryError::new("gpu", "device write", error.to_string()))
    }

    /// Writes one put-off write, and counts its interrupt.
    pub(super) fn land_entry(&self, entry: &Entry) -> Result<(), Error> {
        if super::shared::land(entry, self.memory, self.device.as_ref())? {
            self.raised.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

impl Executor {
    /// Raises the interrupts of the writes a run's memory landed. What it left put off stays
    /// in `pending`, which it shared, for the next run or the landing thread.
    pub(in crate::services::executor) fn carry(&mut self, memory: Ordered<'_>) {
        let raised = memory.take_raised();
        let ident = END_OF_PIPE_EVENT;
        self.events.extend(std::iter::repeat_n(
            GraphicsEvent::EndOfPipe { ident },
            raised,
        ));
    }

    /// Lands every write the runs left put off, waiting for their batches, and answers the
    /// interrupts they raise: for a command thread with nothing else to do.
    pub fn land(&mut self, memory: &dyn GuestAccess) -> Result<Vec<GraphicsEvent>, Error> {
        self.land_keeping(memory).map(|()| self.take_events())
    }

    /// As `land`, for a command thread with nothing queued; but with `by_event` (labels land
    /// as the device passes them, ISSREF.md item 5) and a landing thread serving, only the
    /// writes done land here, waiting for none: that thread lands the rest as they end, and
    /// the command thread is free for the next run.
    pub fn land_idle(
        &mut self,
        memory: &dyn GuestAccess,
        by_event: bool,
    ) -> Result<Vec<GraphicsEvent>, Error> {
        let serving = self.lander.as_ref().is_some_and(|it| it.serving());
        if !(by_event && serving && self.pending.is_pending()) {
            return self.land(memory);
        }
        let ordered =
            Ordered::carrying(memory, Arc::clone(&self.pending)).waiting_for(self.device.clone());
        let landed = ordered.land_done();
        self.carry(ordered);
        landed.map(|()| self.take_events())
    }

    /// As `land`, but the interrupts stay to be taken with the next run's.
    pub fn land_keeping(&mut self, memory: &dyn GuestAccess) -> Result<(), Error> {
        if !self.pending.is_pending() {
            return Ok(());
        }
        let ordered =
            Ordered::carrying(memory, Arc::clone(&self.pending)).waiting_for(self.device.clone());
        let settled = ordered.settle();
        self.carry(ordered);
        settled
    }
}

impl Ordered<'_> {
    /// Lands the writes at the front whose batches are done, waiting for none; stops at the
    /// first that isn't, as a later write never lands before an earlier one.
    pub fn land_done(&self) -> Result<(), Error> {
        let mut queue = self.queue.entries()?;
        while let Some(entry) = queue.front() {
            if entry.done.as_ref().is_some_and(|done| !done.is_done()) {
                break;
            }
            if let Some(done) = &entry.done {
                done.wait()?;
            }
            self.land_entry(entry)?;
            queue.pop_front();
        }
        self.queue.changed(&queue);
        Ok(())
    }

    /// How many interrupts the writes landed since the last call raise.
    pub fn take_raised(&self) -> usize {
        self.raised.swap(0, Ordering::Relaxed)
    }
}

#[cfg(test)]
#[path = "tests/land_idle.rs"]
mod idle_tests;
#[cfg(test)]
#[path = "tests/device_writes.rs"]
mod tests;
