//! The memory a dispatch must bind, from its V#s: what whoever runs it gives the check
//! (`DispatchMemory::bindings`) and copies to and from the device.

use super::dispatch_module::{DispatchModule, refuse};
use super::draw_values::{DrawValues, ReadDword};
use super::{BoundMemory, Error, MemoryRange};
use crate::constants::gfx10::ADDRESS_HIGH_MASK;
use crate::constants::{BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT};

impl DispatchModule {
    /// Each buffer binding's memory: from its V#'s address, the record count, times the
    /// stride when it has one. That is all an access in range can reach, and the check then
    /// shows that every access is in range. A module with an image or a sampler is refused:
    /// no dispatch binds them yet.
    pub fn buffer_memory(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<BoundMemory>, Error> {
        let plan = &self.shader.resources;
        if !plan.images.is_empty() || !plan.samplers.is_empty() {
            return refuse("a dispatch with an image or a sampler has no device path yet");
        }
        let mut values = DrawValues::new(&self.shader.ir, user_data, read);
        let mut found = Vec::new();
        for buffer in &plan.buffers {
            let mut words = [0; 3];
            for (index, word) in (0..).zip(&mut words) {
                let Some(path) = buffer.location.offset(index) else {
                    return refuse(format!("no word {index} after {}", buffer.location));
                };
                *word = values.at(&path)?;
            }
            let [low, high, records] = words;
            let stride = high >> BUFFER_STRIDE_SHIFT & BUFFER_STRIDE_MASK;
            let address = u64::from(high & ADDRESS_HIGH_MASK) << u32::BITS | u64::from(low);
            let bytes = u64::from(stride.max(1)) * u64::from(records);
            found.push(BoundMemory {
                binding: buffer.binding,
                range: MemoryRange { address, bytes },
            });
        }
        Ok(found)
    }
}
