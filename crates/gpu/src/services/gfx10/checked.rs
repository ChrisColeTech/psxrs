//! Guest memory whose every use is checked first. The PS5's queue and its draws use memory
//! through this, so none of them takes a render target's memory for what was drawn.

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

    fn allowed(&self, address: u64, bytes: usize) -> Result<(), RegistryError> {
        (self.check)(address, bytes as u64)
            .map_err(|reason| RegistryError::new(HOST, "guest memory", reason))
    }
}

impl GuestAccess for Checked<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.allowed(address, bytes.len())?;
        self.memory.read(address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.allowed(address, bytes.len())?;
        self.memory.write(address, bytes)
    }
}
