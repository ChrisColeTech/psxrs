//! A draw's storage buffer read from guest memory itself: the range is imported
//! (`VK_EXT_external_memory_host`) instead of copied, because a console V# may cover hundreds
//! of MiB while the shader reads a few dwords, and the console reads the live memory anyway.
//! The import is kept with the batch's held objects, so its memory outlives every draw that
//! uses it.

use std::collections::BTreeMap;
use std::sync::Arc;

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::guest_import_calls::import;

pub(in crate::services::platform) struct GuestImports {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    /// By (import base, bytes): the buffer and its memory.
    spans: BTreeMap<(usize, u64), (vk::Buffer, vk::DeviceMemory)>,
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
            spans: BTreeMap::new(),
        })
    }

    /// The device buffer over `base`, `bytes` long, imported once.
    pub fn buffer(&mut self, base: usize, bytes: u64) -> Result<vk::Buffer, Error> {
        if let Some((buffer, _)) = self.spans.get(&(base, bytes)) {
            return Ok(*buffer);
        }
        let piece = import(&self.context, &self.host, base, bytes)?;
        self.spans
            .insert((base, bytes), (piece.buffer, piece.memory));
        Ok(piece.buffer)
    }
}

impl Drop for GuestImports {
    fn drop(&mut self) {
        // Held objects are let go of only after their batch has finished.
        for (buffer, memory) in std::mem::take(&mut self.spans).into_values() {
            // SAFETY: made on this device, and no submitted work uses them.
            unsafe {
                self.context.device.destroy_buffer(buffer, None);
                self.context.device.free_memory(memory, None);
            }
        }
    }
}
