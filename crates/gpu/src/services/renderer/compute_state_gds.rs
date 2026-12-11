//! The Global Data Share on the dispatch side: the one buffer dispatches and draws share, and
//! the guest's DMA access to it (`gds.rs`, `executor/transfers.rs`).

use std::sync::Arc;

use ash::vk;

use super::{DispatchState, Error};
use crate::services::platform::Compute;

impl DispatchState {
    /// The one Global Data Share, made on first use and kept: the console's own 64 KiB
    /// memory, the same buffer a draw's `ds_append` binds (`bound::Device`). The host zeroes
    /// it once when it is created; after that the guest's state and commands own it.
    pub(crate) fn gds_buffer(&mut self) -> Result<vk::Buffer, Error> {
        self.compute_mut()?.gds_buffer()
    }

    /// The guest's DMA write lands in the one device GDS (`gds.rs`).
    pub(crate) fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        self.compute_mut()?.gds_write(offset, bytes)
    }

    /// A packet that consumes the GDS reads the one device GDS (`gds.rs`).
    pub(crate) fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        self.compute_mut()?.gds_read(offset, bytes)
    }

    fn compute_mut(&mut self) -> Result<&mut Compute, Error> {
        Ok(match &mut self.compute {
            Some(compute) => compute,
            empty => empty.insert(Compute::create(Arc::clone(&self.context))?),
        })
    }
}
