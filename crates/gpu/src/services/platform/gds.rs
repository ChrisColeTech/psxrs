//! The Global Data Share's device buffer: one 64 KiB storage buffer (`GDS_BYTES`), created on
//! the first dispatch or draw that needs it and kept across dispatches, draws and flips. It is
//! the console's own memory: the guest initializes it (a compute `ds_write`, a DMA packet) and
//! the host only zeroes it once, when the buffer comes into being.

use ash::vk;

use super::compute::Compute;
use super::resources::HostBuffer;
use crate::model::Error;

impl Compute {
    /// The Global Data Share's buffer, created once and kept.
    pub fn gds_buffer(&mut self) -> Result<vk::Buffer, Error> {
        Ok(self.gds_host()?.buffer)
    }

    /// The buffer with its host mapping, made on first use.
    fn gds_host(&mut self) -> Result<&mut HostBuffer, Error> {
        // A transfer's source and destination too: the queue makes the guest's DMA transfers
        // into and out of it (`wave_gds.rs`).
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER
            | vk::BufferUsageFlags::TRANSFER_DST
            | vk::BufferUsageFlags::TRANSFER_SRC;
        let size = crate::constants::GDS_BYTES;
        if self.gds.is_none() {
            // A draw's `ds_append` is an atomic per pixel on it (First Light's 480x270 pass
            // spent about 12 ms of device time a draw with it in the host's memory, across the
            // bus): it lives in the card's memory where the host can still map it.
            let mut buffer = HostBuffer::device_near(&self.context, size, usage)?;
            // The console's GDS comes up zeroed; after this the guest's commands own it.
            buffer.bytes_mut().fill(0);
            self.gds = Some(buffer);
        }
        self.gds
            .as_mut()
            .ok_or_else(|| Error::Driver("the Global Data Share has no buffer".into()))
    }

    /// Writes `bytes` to the GDS at `offset`, as the guest's DMA packet does. The caller has
    /// waited for the device, so no recorded command is using the mapping.
    pub fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        let range = gds_range(offset, bytes.len())?;
        self.gds_host()?.bytes_mut()[range].copy_from_slice(bytes);
        Ok(())
    }

    /// Reads the GDS at `offset` into `bytes`, for a packet that consumes it. The caller has
    /// waited for the device, so the mapping holds what the shaders wrote.
    pub fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        let range = gds_range(offset, bytes.len())?;
        bytes.copy_from_slice(&self.gds_host()?.bytes()[range]);
        Ok(())
    }
}

/// `[offset, offset + length)` inside the 64 KiB GDS, or the range that leaves it, by name.
fn gds_range(offset: u64, length: usize) -> Result<std::ops::Range<usize>, Error> {
    let start = usize::try_from(offset)
        .map_err(|_| Error::Driver(format!("a GDS offset of {offset:#x} is too large")))?;
    start
        .checked_add(length)
        .filter(|end| *end <= crate::constants::GDS_BYTES as usize)
        .map(|end| start..end)
        .ok_or_else(|| {
            Error::Driver(format!(
                "{length} bytes at GDS {offset:#x} leave its {} bytes",
                crate::constants::GDS_BYTES
            ))
        })
}
