//! Guest memory that notes every range read through it (`draw_record.rs`): a draw's request
//! built on it leaves the list of what the draw reads, with no second account of where a
//! request looks. It has no write watch and no sections, so nothing is taken as unchanged or
//! bound in place: every byte the request holds was read here.

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

pub(super) struct Noting<'a> {
    memory: &'a dyn GuestAccess,
    ranges: Mutex<Vec<(u64, u64)>>,
}

impl<'a> Noting<'a> {
    pub fn new(memory: &'a dyn GuestAccess) -> Self {
        Self {
            memory,
            ranges: Mutex::default(),
        }
    }

    /// The ranges read so far, as (address, bytes), in the order they were read.
    pub fn ranges(&self) -> Vec<(u64, u64)> {
        self.ranges.lock().map(|it| it.clone()).unwrap_or_default()
    }
}

impl GuestAccess for Noting<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.memory.read(address, bytes)?;
        if let Ok(mut ranges) = self.ranges.lock() {
            ranges.push((address, bytes.len() as u64));
        }
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.memory.write(address, bytes)
    }
}

#[cfg(test)]
#[path = "tests/draw_record_noting.rs"]
mod tests;
