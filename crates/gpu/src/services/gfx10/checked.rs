//! Guest memory whose every use is checked first. The PS5's queue and its draws use memory
//! through this, so none of them takes a render target's memory for what was drawn.
//!
//! **Any new packet that reads or writes guest memory must use it too: a dispatch, with every
//! buffer and image it binds, a DMA, a copy or a fill.** A target's ranges have its stencil and
//! HTILE in them. A draw that writes depth changes the HTILE on the console, and never here, so
//! whatever reads that memory afterwards would get old bytes. Only `renderer/gfx10/htile.rs`
//! reads a target's memory without this. It compares HTILE with what it held at the clear, and
//! uses it for nothing else.

use os::watch::{Stamp, Watched};
use os::{GuestAccess, RegistryError};

use crate::constants::HOST;

/// Why this many bytes at this address must not be used.
type Check<'a> = &'a (dyn Fn(u64, u64) -> Result<(), String> + Sync);

pub(crate) struct Checked<'a> {
    memory: &'a dyn GuestAccess,
    check: Check<'a>,
}

impl<'a> Checked<'a> {
    pub fn new(memory: &'a dyn GuestAccess, check: Check<'a>) -> Self {
        Self { memory, check }
    }

    /// `use_of` is what the caller does with the bytes: the refusal names it.
    fn allowed(&self, use_of: &str, address: u64, bytes: usize) -> Result<(), RegistryError> {
        (self.check)(address, bytes as u64)
            .map_err(|reason| RegistryError::new(HOST, format!("guest memory {use_of}"), reason))
    }
}

impl GuestAccess for Checked<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.allowed("read", address, bytes.len())?;
        self.memory.read(address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.allowed("write", address, bytes.len())?;
        self.memory.write(address, bytes)
    }

    /// Only a range this memory allows can be unchanged: a refused one is "unknown", so the
    /// caller reads, and is refused as before (READS.md (g)).
    fn watch(&self, address: u64, length: u64, since: Option<Stamp>) -> Watched {
        let Ok(length_bytes) = usize::try_from(length) else {
            return Watched::unknown();
        };
        match self.allowed("watch", address, length_bytes) {
            Ok(()) => self.memory.watch(address, length, since),
            Err(_) => Watched::unknown(),
        }
    }

    /// A range this memory refuses can't say: it is read whole, and refused as before.
    fn written_since(&self, address: u64, length: u64, since: Stamp) -> Option<Vec<(u64, u64)>> {
        let bytes = usize::try_from(length).ok()?;
        self.allowed("watch", address, bytes).ok()?;
        self.memory.written_since(address, length, since)
    }

    /// One report for the looks this memory allows (S7c-1); a refused one is unknown.
    fn watch_many(&self, looks: &[(u64, u64, Option<Stamp>)]) -> Vec<Watched> {
        let allowed = |&(address, length, _): &(u64, u64, Option<Stamp>)| {
            usize::try_from(length).is_ok_and(|bytes| self.allowed("watch", address, bytes).is_ok())
        };
        crate::services::watch_many::forward(looks, allowed, |kept| self.memory.watch_many(kept))
    }
}

#[cfg(test)]
#[path = "tests/checked.rs"]
mod tests;
