//! Choosing a memory type on the context's device, and naming where its pipeline cache is kept
//! (moved out of `context.rs` for its length).

use std::path::Path;

use ash::vk;

use super::context::Context;
use crate::model::Error;

impl Context {
    /// A memory type that satisfies `requirements` and has every flag in `flags`.
    pub fn memory_type(
        &self,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<u32, Error> {
        (0..self.memory.memory_type_count)
            .find(|index| {
                let supported = requirements.memory_type_bits & (1 << index) != 0;
                let available = self.memory.memory_types[*index as usize].property_flags;
                supported && available.contains(flags)
            })
            .ok_or_else(|| Error::Device {
                index: crate::constants::PHYSICAL_DEVICE_INDEX,
                reason: format!("no memory type with {flags:?}"),
            })
    }

    /// Keeps the device's pipeline cache in `path` from now on, merging what a valid file
    /// already holds; the line says what happened (docs/12 F9).
    #[allow(dead_code)] // The test crates that include this file never keep a cache.
    pub fn keep_pipeline_cache(&self, path: &Path) -> Result<String, Error> {
        self.pipeline_cache.load(&self.device, path)
    }

    /// Writes the pipeline cache to its file now, when one is named; the line says where.
    #[allow(dead_code)] // The test crates that include this file never keep a cache.
    pub fn save_pipeline_cache(&self) -> Result<Option<String>, String> {
        self.pipeline_cache.save(&self.device)
    }
}
