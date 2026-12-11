//! What the render device answers about itself without changing anything: its kept textures
//! and whether a read past a buffer reads 0.

use ash::vk;

use super::KeptIndex;
use super::RenderDevice;
use crate::services::platform::HostSpans;

impl RenderDevice {
    /// The kept textures, to look at without the device: a look changes nothing, isn't a use,
    /// and never ends a batch.
    pub fn texture_index(&self) -> KeptIndex {
        self.held.textures.index()
    }

    /// Whether a read past a bound buffer reads 0 (`Supported::robust_buffers`).
    pub fn robust_buffers(&self) -> bool {
        self.context.supported.robust_buffers
    }

    /// The alignment a storage buffer's descriptor offset needs
    /// (`minStorageBufferOffsetAlignment`).
    pub fn storage_alignment(&self) -> u64 {
        self.context
            .properties
            .limits
            .min_storage_buffer_offset_alignment
    }

    /// The guest spans draws bind on this device: aligned for its storage descriptors, and
    /// copying small read-only ranges on a card with memory of its own (`HostSpans::copies`).
    pub fn host_spans(&self) -> HostSpans {
        let local = self.context.properties.device_type == vk::PhysicalDeviceType::DISCRETE_GPU;
        HostSpans::aligned(self.storage_alignment()).copying(local)
    }
}
