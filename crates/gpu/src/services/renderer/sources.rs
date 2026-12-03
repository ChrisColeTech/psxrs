//! What was made from guest memory, kept with **every byte that was read to make it**. Each
//! use reads the same places again and compares them all, so any write that changed a byte is
//! noticed, whoever made it. The compare is exact (a checksum could miss a change).

use std::sync::{Arc, Mutex, PoisonError};

use os::{GuestAccess, RegistryError};

use crate::constants::PREPARE_SCRATCH_BYTES;
use crate::model::Error;
use crate::services::kept::Kept;

/// A place in guest memory and what it held.
type Read = (u64, Vec<u8>);

struct Source<T> {
    reads: Vec<Read>,
    value: Arc<T>,
}

/// Values by the address that they were made from.
pub(super) struct Sources<T>(Kept<u64, Source<T>>, Vec<u8>);

/// Guest memory that notes each read.
struct Noting<'a> {
    memory: &'a dyn GuestAccess,
    reads: Mutex<Vec<Read>>,
}

impl GuestAccess for Noting<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.memory.read(address, bytes)?;
        let mut reads = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        // A program's first words are read again with the rest of it: one read checks both,
        // when they agree. When they don't, both stay, and can't both be found again.
        reads.retain(|(start, held)| *start != address || !bytes.starts_with(held));
        reads.push((address, bytes.to_vec()));
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.memory.write(address, bytes)
    }
}

fn unchanged(reads: &[Read], memory: &dyn GuestAccess, scratch: &mut Vec<u8>) -> bool {
    reads.iter().all(|(address, held)| {
        let mut temporary = Vec::new();
        let now = if held.len() <= PREPARE_SCRATCH_BYTES {
            &mut *scratch
        } else {
            &mut temporary
        };
        if now.capacity() < held.len() {
            now.reserve_exact(held.len() - now.len());
        }
        now.resize(held.len(), 0);
        let same = memory.read(*address, now).is_ok() && *now == *held;
        now.clear();
        if scratch.capacity() > PREPARE_SCRATCH_BYTES {
            *scratch = Vec::new();
        }
        same
    })
}

impl<T> Sources<T> {
    pub fn new(limit: usize) -> Self {
        Self(Kept::new(limit), Vec::new())
    }

    /// The kept value when everything read for it is unchanged, or a new one from `make`,
    /// which may depend only on the address and what it reads. A failure keeps nothing.
    pub fn get(
        &mut self,
        address: u64,
        memory: &dyn GuestAccess,
        make: impl FnOnce(&dyn GuestAccess) -> Result<T, Error>,
    ) -> Result<Arc<T>, Error> {
        if let Some(source) = self.0.get(&address)
            && unchanged(&source.reads, memory, &mut self.1)
        {
            return Ok(Arc::clone(&source.value));
        }
        let noting = Noting {
            memory,
            reads: Mutex::default(),
        };
        let value = Arc::new(make(&noting)?);
        let reads = noting.reads.into_inner();
        let reads = reads.unwrap_or_else(PoisonError::into_inner);
        let source = self.0.add(address, Source { reads, value });
        Ok(Arc::clone(&source.value))
    }
}

#[cfg(test)]
#[path = "tests/sources.rs"]
mod tests;
