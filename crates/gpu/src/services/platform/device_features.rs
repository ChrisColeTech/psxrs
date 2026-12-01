//! What the device can do that a draw may need and that not every device has. A device without
//! it is still used, and the draw that needs it is refused or drawn another way.

use ash::{Instance, vk};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Supported {
    pub anisotropic: bool,
    /// Rectangle lists: a geometry stage makes the rectangles, and a query counts them.
    pub rectangles: bool,
}

impl Supported {
    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        // SAFETY: physical belongs to instance and the features are returned by value.
        let features = unsafe { instance.get_physical_device_features(physical) };
        let on = |feature: vk::Bool32| feature == vk::TRUE;
        Self {
            anisotropic: on(features.sampler_anisotropy),
            rectangles: on(features.geometry_shader) && on(features.pipeline_statistics_query),
        }
    }

    /// The features to turn on: the ones every device must have, and these.
    pub(super) fn features(&self) -> vk::PhysicalDeviceFeatures {
        vk::PhysicalDeviceFeatures::default()
            .depth_clamp(true)
            .sampler_anisotropy(self.anisotropic)
            .texture_compression_bc(true)
            .geometry_shader(self.rectangles)
            .pipeline_statistics_query(self.rectangles)
    }
}
