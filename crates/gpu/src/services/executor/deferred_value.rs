//! The word a guest address holds once the writes put off before it land, in packet order: what
//! a later packet of the same queue sees on the console, where the command processor writes an
//! end-of-pipe or end-of-shader label in order (`wait_order.rs`).

use super::Ordered;
use crate::constants::overlap as words;
use crate::model::Error;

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
        let queue = (self.queue.lock()).map_err(|_| Error::Driver(words::DEFERRED.into()))?;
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
}
