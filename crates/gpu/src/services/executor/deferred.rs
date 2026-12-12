//! Bounded packet-ordered writes, carrying the exact submission proof that precedes each.
use super::memory;
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::phases::{Phase, timed_uncounted};
use os::{GuestAccess, RegistryError, watch};
/// Guest byte ranges (address, length).
type Ranges = Vec<(u64, u64)>;
use std::sync::Arc;

pub(super) struct Entry {
    body: [u32; 5],
    address: u64,
    length: u64,
    done: Option<Done>,
    /// Its place in the packets' order (`Shared::push`).
    serial: u64,
    /// The device's queue writes its words too, after its batch (`deferred_value.rs`).
    queued: bool,
}

/// The writes put off, kept from run to run (`deferred_carry.rs`) and shared with the thread
/// that lands them as their batches end (`deferred_shared.rs`).
pub(super) type Pending = Arc<Shared>;

pub(super) struct Ordered<'a> {
    pub memory: &'a dyn GuestAccess,
    queue: Pending,
    /// The end-of-pipe interrupts of the writes landed so far, to be raised.
    raised: std::sync::atomic::AtomicUsize,
    /// The device work in flight the host's own reads and writes wait for (W3).
    device: Option<std::sync::Arc<dyn super::DeviceWrites>>,
}

impl Ordered<'_> {
    /// Validate before submitting anything or writing bytes, including interrupt-only forms.
    pub fn validate(body: &[u32]) -> Result<[u32; 5], Error> {
        let body = memory::words(body).map_err(|reason| Error::command(0, reason))?;
        let [_, _, control, _, _] = body;
        let (interrupt, select) = (control >> 24 & 3, control >> 29);
        if select > 4 || interrupt == 3 || (interrupt == 1 && select != 0) {
            return Err(Error::command(
                0,
                format!("{} {control:#x}", words::EOP_CONTROL),
            ));
        }
        Ok(body)
    }

    pub fn push(&self, body: [u32; 5], done: Option<Done>) -> Result<(), Error> {
        let synchronous = done.is_none();
        if self.queue.entries()?.len() >= words::DEFERRED_LIMIT {
            self.settle()?;
        }
        let [_, low, control, _, _] = body;
        let address = u64::from(low) | u64::from(control & 0xffff) << 32;
        let length = match control >> 29 {
            0 => 0,
            1 => 4,
            _ => 8,
        };
        // Its batch's proof, and that of the dispatches sent before it, which the queue runs
        // first: with both done, everything before the packet has ended on the device.
        let sent = self.device.as_ref().and_then(|device| device.sent());
        let done = done.map(|batch| sent.map_or(batch.clone(), |runs| batch.after(runs)));
        let entry = Entry {
            body,
            address,
            length,
            done,
            serial: 0,
            queued: false,
        };
        self.queue.push(entry)?;
        if synchronous {
            self.settle()?;
        }
        Ok(())
    }

    /// A later completion never bypasses an earlier packet. Failed waits leave entries intact.
    pub fn settle(&self) -> Result<(), Error> {
        self.through(None)
    }

    /// Lands the writes put off, the oldest first, up to the one with serial `last` (every
    /// one, for `None`), waiting for each one's batch. The landing thread may have landed
    /// some of them already.
    fn through(&self, last: Option<u64>) -> Result<(), Error> {
        let mut queue = self.queue.entries()?;
        while let Some(entry) = queue.front() {
            if last.is_some_and(|last| entry.serial > last) {
                break;
            }
            if let Some(done) = &entry.done {
                timed_uncounted(Phase::BatchWaits, || done.wait())?;
            }
            self.land_entry(entry)?;
            queue.pop_front();
        }
        self.queue.changed(&queue);
        Ok(())
    }

    /// Every deferred write to bytes of this range lands now, so a later write there by the
    /// device itself is not undone by one of them.
    /// Only the put-off writes: the device work in flight is ordered with the write by the
    /// queue, which makes it (`operation.rs`).
    pub fn land(&self, address: u64, length: u64) -> Result<(), Error> {
        self.landed(address, length)
            .map_err(|error| Error::Driver(error.to_string()))
    }

    fn before(&self, address: u64, length: u64, write: bool) -> Result<(), RegistryError> {
        self.device_before(address, length, write)?;
        self.landed(address, length)
    }

    fn landed(&self, address: u64, length: u64) -> Result<(), RegistryError> {
        if !self.queue.is_pending() {
            return Ok(());
        }
        let check = || {
            let queue = self.queue.entries()?;
            let reached = |entry: &&Entry| {
                entry.length != 0
                    && length != 0
                    && address < entry.address.saturating_add(entry.length)
                    && entry.address < address.saturating_add(length)
            };
            let last = queue.iter().rfind(reached).map(|entry| entry.serial);
            drop(queue);
            if let Some(last) = last {
                use crate::services::measured::{Span, spent};
                spent(Span::OverlapWaits, || self.through(Some(last)))?;
            }
            Ok::<_, Error>(())
        };
        check().map_err(|error| RegistryError::new("gpu", "deferred write", error.to_string()))
    }
}

#[path = "deferred_carry.rs"]
mod carry;
#[path = "deferred_shared.rs"]
mod shared;
pub(super) use shared::Shared;
#[cfg(test)]
#[path = "tests/overlap_deferred.rs"]
mod tests;
#[path = "deferred_value.rs"]
mod value;
pub(super) use value::InOrder;

impl GuestAccess for Ordered<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.before(address, bytes.len() as u64, false)?;
        self.memory.read(address, bytes)
    }
    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.before(address, bytes.len() as u64, true)?;
        self.memory.write(address, bytes)
    }
    fn watch(&self, address: u64, length: u64, since: Option<watch::Stamp>) -> watch::Watched {
        match self.before(address, length, false) {
            Ok(()) => self.memory.watch(address, length, since),
            Err(_) => watch::Watched::unknown(),
        }
    }

    /// A range this memory refuses can't say: it is read whole, and refused as before.
    fn written_since(&self, address: u64, length: u64, since: watch::Stamp) -> Option<Ranges> {
        let allowed = self.before(address, length, false).is_ok();
        allowed.then(|| self.memory.written_since(address, length, since))?
    }

    /// One report for the looks this memory allows (S7c-1); a refused one is unknown.
    fn watch_many(&self, looks: &[(u64, u64, Option<watch::Stamp>)]) -> Vec<watch::Watched> {
        let allowed = |&(address, length, _): &(u64, u64, Option<watch::Stamp>)| {
            self.before(address, length, false).is_ok()
        };
        crate::services::watch_many::forward(looks, allowed, |kept| self.memory.watch_many(kept))
    }

    /// A read by address may reach any range: every deferred write lands first.
    fn sections(&self) -> Option<&dyn os::sections::GuestSections> {
        self.through(None).ok()?;
        self.memory.sections()
    }

    /// As `sections`, landing only the put-off writes that reach the range.
    fn sections_for(&self, address: u64, length: u64) -> Option<&dyn os::sections::GuestSections> {
        self.landed(address, length).ok()?;
        self.memory.sections()
    }
    fn queue_pending(&self, at: u64, bytes: u64, queue: &mut dyn FnMut(u64, u32) -> bool) -> bool {
        self.queue_words((at, bytes), queue)
    }
}
