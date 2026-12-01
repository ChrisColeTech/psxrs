//! What the device can do that a draw may need and that not every device has. A device without
//! it is still used, and the draw that needs it is refused or drawn another way.

use ash::prelude::VkResult;
use ash::{Instance, vk};

use super::context::vk_error;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Supported {
    pub anisotropic: bool,
    /// Rectangle lists: a geometry stage makes the rectangles, and a query counts them.
    pub rectangles: bool,
    /// An exact count of the samples a draw passes (`render/samples.rs`).
    pub exact_samples: bool,
    /// A module may ask to keep 32-bit NaN, infinity and -0.0
    /// (`shaderSignedZeroInfNanPreserveFloat32`). It is a property: nothing turns it on, and
    /// a module that asks is invalid without it.
    pub preserves_special_floats: bool,
    /// A viewport's depth range may go outside 0 to 1 (`VK_EXT_depth_range_unrestricted`,
    /// which has no feature to turn on). A range inside it works as it does without.
    pub unrestricted_depth_range: bool,
}

impl Supported {
    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        // SAFETY: physical belongs to instance and the list is returned by value.
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) };
        let (unrestricted_depth_range, problem) = unrestricted_depth_range(extensions);
        if let Some(problem) = problem {
            eprintln!("{problem}");
        }
        // SAFETY: physical belongs to instance and the features are returned by value.
        let features = unsafe { instance.get_physical_device_features(physical) };
        let on = |feature: vk::Bool32| feature == vk::TRUE;
        let mut floats = vk::PhysicalDeviceFloatControlsProperties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut floats);
        // SAFETY: physical belongs to instance, which is for Vulkan 1.3, and the chained
        // structure lives through the call.
        unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
        Self {
            preserves_special_floats: on(floats.shader_signed_zero_inf_nan_preserve_float32),
            unrestricted_depth_range,
            anisotropic: on(features.sampler_anisotropy),
            rectangles: on(features.geometry_shader) && on(features.pipeline_statistics_query),
            exact_samples: on(features.occlusion_query_precise),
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
            .occlusion_query_precise(self.exact_samples)
    }
}

/// Whether the device's list of extensions has the one for any depth range. A list that can't
/// be read counts as one without it, with a line for the log: only some PS5 draws need it, and
/// they stop by name. Device creation reads the list for nothing else.
fn unrestricted_depth_range(
    extensions: VkResult<Vec<vk::ExtensionProperties>>,
) -> (bool, Option<String>) {
    let name = ash::ext::depth_range_unrestricted::NAME;
    match extensions {
        Ok(all) => {
            let mut names = all.iter().map(|it| it.extension_name_as_c_str());
            (names.any(|it| it == Ok(name)), None)
        }
        Err(error) => {
            let error = vk_error("device-extension enumeration", error);
            let name = name.to_string_lossy();
            (false, Some(format!("{name} isn't used: {error}")))
        }
    }
}

#[cfg(test)]
#[path = "tests/device_features.rs"]
mod tests;
