//! A draw's storage buffer read from guest memory itself: the range is imported
//! (`VK_EXT_external_memory_host`) instead of copied, because a console V# may cover hundreds
//! of MiB while the shader reads a few dwords, and the console reads the live memory anyway.
//! Imports are cut on a grid (`host_spans::IMPORT_CHUNK`), so the many buffers of a frame
//! share a few of them, and kept from batch to batch until memory is taken away
//! (`HostSpan::removals`). Each draw holds the imports it binds (`DrawObjects::guest_chunks`):
//! when memory goes the kept ones are let go of, and each is freed once the last batch using
//! it has finished, so no import outlives the memory it was made over while the device reads
//! it. Committing memory or changing its protection keeps them: the window's pages stay.

use std::collections::BTreeMap;
use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::guest_import_calls::import;
use crate::services::renderer::request::GuestRange;

/// The most imports kept at once; more start the kept set again.
const KEPT_IMPORTS: usize = 4096;

/// One import: a buffer over a piece of guest memory, and the memory it was imported as.
pub(in crate::services::platform) struct GuestChunk {
    context: Arc<Context>,
    pub buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}

impl Drop for GuestChunk {
    fn drop(&mut self) {
        // SAFETY: made on this device; the last holder is the kept map or a draw whose batch
        // has finished, so no submitted work uses it.
        unsafe {
            self.context.device.destroy_buffer(self.buffer, None);
            self.context.device.free_memory(self.memory, None);
        }
    }
}

pub(in crate::services::platform) struct GuestImports {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    /// The removal count the kept imports were made at.
    removals: u64,
    /// By (import base, bytes).
    spans: BTreeMap<(usize, u64), Arc<GuestChunk>>,
}

impl GuestImports {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        if !context.supported.guest_addresses {
            let reason = "the device can't import guest memory (VK_EXT_external_memory_host)";
            return Err(Error::Driver(reason.into()));
        }
        let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
        Ok(Self {
            context: Arc::clone(context),
            host,
            removals: 0,
            spans: BTreeMap::new(),
        })
    }

    /// The import holding `range`, made once until memory is taken away.
    pub fn chunk(&mut self, range: &GuestRange) -> Result<Arc<GuestChunk>, Error> {
        if range.removals != self.removals || self.spans.len() >= KEPT_IMPORTS {
            // Draws already recorded hold what they bind; the rest go now.
            self.spans.clear();
            self.removals = range.removals;
        }
        let key = (range.base, range.import);
        if let Some(chunk) = self.spans.get(&key) {
            return Ok(Arc::clone(chunk));
        }
        let piece = import(&self.context, &self.host, range.base, range.import)?;
        let chunk = Arc::new(GuestChunk {
            context: Arc::clone(&self.context),
            buffer: piece.buffer,
            memory: piece.memory,
        });
        self.spans.insert(key, Arc::clone(&chunk));
        Ok(chunk)
    }
}
