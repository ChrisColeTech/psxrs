//! The Global Data Share's device buffer: one 64 KiB storage buffer (`GDS_BYTES`), created on
//! the first dispatch that needs it and kept across dispatches (`renderer/compute_state.rs`
//! binds it through `Kind::Kept`).

use ash::vk;

use super::compute::Compute;
use super::resources::HostBuffer;
use crate::model::Error;

impl Compute {
    /// The Global Data Share's buffer, created once and kept.
    pub fn gds_buffer(&mut self) -> Result<vk::Buffer, Error> {
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let size = crate::constants::GDS_BYTES;
        if self.gds.is_none() {
            self.gds = Some(HostBuffer::create(&self.context, size, usage)?);
        }
        self.gds
            .as_ref()
            .map(|buffer| buffer.buffer)
            .ok_or_else(|| Error::Driver("the Global Data Share has no buffer".into()))
    }
}
