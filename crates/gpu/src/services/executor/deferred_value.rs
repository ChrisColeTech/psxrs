//! The word a guest address holds once the writes put off before it land, in packet order: what
//! a later packet of the same queue sees on the console, where the command processor writes an
//! end-of-pipe or end-of-shader label in order (`wait_order.rs`).

use super::{Entry, Ordered};
use crate::model::Error;
use crate::services::measured::dispatch_cost::{recorder_cost, resolve};

/// The dword at an address in queue order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::services::executor) enum InOrder {
    /// No write put off covers it: memory holds it.
    Memory,
    /// The last write put off there leaves this.
    Value(u32),
    /// A write put off covers part of it, or writes a clock: it can't be told here.
    Unknown,
}

impl Ordered<'_> {
    /// The dword at `address` (4-byte aligned) once the writes put off land.
    pub(in crate::services::executor) fn in_order(&self, address: u64) -> Result<InOrder, Error> {
        let queue = self.queue.entries()?;
        let mut found = InOrder::Memory;
        for entry in queue.iter().filter(|entry| entry.length != 0) {
            let (start, end) = (entry.address, entry.address.saturating_add(entry.length));
            if address.saturating_add(4) <= start || end <= address {
                continue;
            }
            let [_, _, control, low, high] = entry.body;
            found = match (control >> 29, address.checked_sub(start)) {
                (1 | 2, Some(0)) => InOrder::Value(low),
                (2, Some(4)) => InOrder::Value(high),
                _ => InOrder::Unknown,
            };
        }
        Ok(found)
    }

    /// `GuestAccess::queue_pending`: the put-off writes that reach the range stay put off,
    /// for the guest and their interrupts, and `queue` writes their words on the device's
    /// queue, once each, after their batches there (docs/waves/FPS2-FL.md step 3). False
    /// when one has no proof or writes a clock, or `queue` refuses: those are landed.
    pub(super) fn queue_words(
        &self,
        (address, length): (u64, u64),
        queue: &mut dyn FnMut(u64, u32) -> bool,
    ) -> bool {
        if !self.queue.is_pending() {
            return true;
        }
        let mut found = Vec::new();
        {
            let Ok(entries) = self.queue.entries() else {
                return false;
            };
            let reached = |entry: &&Entry| {
                let end = entry.address.saturating_add(entry.length);
                entry.length != 0 && address < end && entry.address < address.saturating_add(length)
            };
            for entry in entries.iter().filter(reached).filter(|entry| !entry.queued) {
                let [_, _, control, low, high] = entry.body;
                let words = match (control >> 29, &entry.done) {
                    (1, Some(_)) => [Some(low), None],
                    (2, Some(_)) => [Some(low), Some(high)],
                    (1 | 2, None) => {
                        resolve::missing_proof();
                        return false;
                    }
                    _ => return false,
                };
                found.push((entry.serial, entry.address, words, entry.done.clone()));
            }
        }
        for (serial, address, words, done) in found {
            // Its batch is on the queue before the caller's work is sent.
            if done.is_some_and(|done| resolve::sent(|| recorder_cost::proof(&done)).is_err()) {
                return false;
            }
            let places = [address, address + 4];
            let mut words = places.into_iter().zip(words);
            if !words.all(|(place, word)| word.is_none_or(|word| queue(place, word))) {
                return false;
            }
            if let Ok(mut entries) = self.queue.entries() {
                let entry = entries.iter_mut().find(|entry| entry.serial == serial);
                entry.into_iter().for_each(|entry| entry.queued = true);
            }
        }
        true
    }
}
