//! The memory a dispatch must bind, from its V#s: what whoever runs it gives the check
//! (`DispatchMemory::bindings`) and copies to and from the device.

use super::built_buffers::built_words;
use super::dispatch_module::{DispatchModule, refuse};
use super::dispatch_tables::{TableImages, table_images};
use super::draw_values::{DrawValues, ReadDword};
use super::{BoundMemory, Error, Generation, MemoryRange};
use crate::constants::gfx10::ADDRESS_HIGH_MASK;
use crate::constants::{
    BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, GFX7_ADDRESS_HIGH_MASK, IMAGE_DESCRIPTOR_DWORDS,
    IMAGE_DESCRIPTOR_SHORT_DWORDS,
};

impl DispatchModule {
    /// Each buffer binding's memory, formatted loads' included: from its V#'s address, the
    /// record count, times the stride when it has one. That is all an access in range can reach, and the check then
    /// shows that every access is in range. An image's memory comes from its T#
    /// (`image_words`), which whoever runs the dispatch knows the layout of. A sampler has no
    /// memory: its words are in the approval (`DispatchInputs::samplers`).
    pub fn buffer_memory(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<BoundMemory>, Error> {
        let plan = &self.shader.resources;
        let mut values = DrawValues::new(&self.shader.ir, user_data, read, self.generation);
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
            let high_mask = match self.generation {
                Generation::Gfx7 => GFX7_ADDRESS_HIGH_MASK,
                Generation::Gfx10 => ADDRESS_HIGH_MASK,
            };
            let address = u64::from(high & high_mask) << u32::BITS | u64::from(low);
            let bytes = u64::from(stride.max(1)) * u64::from(records);
            // A structured buffer is bounded by its element index, not its bytes (Sea Islands
            // ISA, buffer range checking: with a stride, out of range when the index is at
            // least the record count): its last element's dword is in range
            // whole, though the V#'s bytes end inside it (First Light's `d7fe6238` reads a
            // 16-bit index at byte 244 of 246; a binding of 246 bytes holds 61 dwords).
            let bytes = match stride > 1 {
                true => bytes.next_multiple_of(4),
                false => bytes,
            };
            found.push(BoundMemory {
                binding: buffer.binding,
                range: MemoryRange { address, bytes },
            });
        }
        // A formatted load's: the bytes it can reach (`dispatch_fetched.rs`).
        for (binding, load) in self.fetched_loads(&mut values)? {
            let range = Self::fetched_memory(&load)?;
            found.push(BoundMemory { binding, range });
        }
        Ok(found)
    }

    /// Each image binding's T#, by binding, those the dispatch works out last. A short T#
    /// leaves its upper four words zero.
    pub fn image_words(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<(u32, [u32; 8])>, Error> {
        let mut values = DrawValues::new(&self.shader.ir, user_data, read, self.generation);
        let mut found = Vec::new();
        for image in &self.shader.resources.images {
            let count = match image.short_descriptor {
                true => IMAGE_DESCRIPTOR_SHORT_DWORDS,
                false => IMAGE_DESCRIPTOR_DWORDS,
            };
            let mut words = [0; 8];
            for (index, word) in (0..).zip(words.iter_mut().take(count)) {
                let Some(path) = image.location.offset(index) else {
                    return refuse(format!("no word {index} after {}", image.location));
                };
                *word = values.at(&path)?;
            }
            found.push((image.binding, words));
        }
        let built = self.shader.built_image_values();
        let built = built_words(&self.shader.ir, &built, &mut values)?;
        let bindings = self.shader.resources.built_images.iter();
        found.extend(bindings.map(|image| image.binding).zip(built));
        Ok(found)
    }

    /// Each bindless table of T#s (`resources.table_images`), by binding: every whole T# in
    /// the table's memory, in order (`dispatch_tables.rs`), for working out the memory of the
    /// table's binding before the check, as `image_words` is for an image's.
    pub fn table_image_words(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<TableImages, Error> {
        let mut values = DrawValues::new(&self.shader.ir, user_data, read, self.generation);
        table_images(self, &mut values)
    }
}
