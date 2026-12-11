//! Choosing a memory type on the context's device, and naming where its pipeline cache is kept
//! (moved out of `context.rs` for its length).

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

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

    /// Keeps the device's pipeline cache in `path` from now on, loading what a valid file
    /// already holds on a thread of its own (`pipeline_cache_load.rs`); the line says what
    /// happened, and the thread's line when it is loaded (docs/12 F9).
    #[allow(dead_code)] // The test crates that include this file never keep a cache.
    pub fn keep_pipeline_cache(self: &Arc<Self>, path: &Path) -> String {
        let payload = match self.pipeline_cache.name_file(path) {
            Ok(payload) => payload,
            Err(line) => return line,
        };
        let (shown, length) = (path.display().to_string(), payload.len());
        self.pipeline_cache.set_loading(true);
        let context = Arc::clone(self);
        let started = std::thread::Builder::new()
            .name("pipeline-cache-load".to_owned())
            .spawn(move || {
                let start = Instant::now();
                match context.pipeline_cache.load(&context.device, &payload) {
                    Ok(()) => eprintln!(
                        "pipeline cache {shown}: {length} bytes loaded in {:.0} ms",
                        start.elapsed().as_secs_f64() * 1000.0
                    ),
                    Err(error) => eprintln!("pipeline cache {shown}: not loaded: {error}"),
                }
                context.pipeline_cache.set_loading(false);
            });
        match started {
            Ok(_) => format!(
                "pipeline cache {}: {length} bytes being loaded",
                path.display()
            ),
            Err(error) => {
                self.pipeline_cache.set_loading(false);
                format!("pipeline cache {}: not loaded: {error}", path.display())
            }
        }
    }

    /// Returns once the pipeline cache holds what its file held (at once when nothing loads).
    #[allow(dead_code)] // The test crates that include this file never keep a cache.
    pub fn wait_pipeline_cache(&self) {
        self.pipeline_cache.wait_loaded();
    }

    /// Writes the pipeline cache to its file now, when one is named; the line says where.
    #[allow(dead_code)] // The test crates that include this file never keep a cache.
    pub fn save_pipeline_cache(&self) -> Result<Option<String>, String> {
        self.pipeline_cache.save(&self.device)
    }
}
