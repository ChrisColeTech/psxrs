use ash::vk;

use crate::services::platform::context::Context;

impl Context {
    /// What the device can do with optimally tiled images of this format.
    pub fn format_features(&self, format: vk::Format) -> vk::FormatFeatureFlags {
        // SAFETY: the physical device belongs to the live instance, and the properties are
        // returned by value.
        let properties = unsafe {
            self.instance
                .get_physical_device_format_properties(self.physical, format)
        };
        properties.optimal_tiling_features
    }
}
