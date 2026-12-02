//! What the device can do that a draw may need and that not every device has. A device without
//! it is still used, and the draw that needs it is refused or drawn another way.

use std::ffi::{CStr, c_char};

use ash::prelude::VkResult;
use ash::{Instance, vk};

use super::context::vk_error;
use super::depth_clamp;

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
    /// Depth may be clamped to a range of its own, and not to the viewport's: the device has
    /// `VK_EXT_depth_clamp_control` and its feature, and both are turned on.
    pub depth_clamp_control: bool,
}

/// The extensions that only some devices have, in the order that `listed` answers.
const OPTIONAL: [&CStr; 2] = [ash::ext::depth_range_unrestricted::NAME, depth_clamp::NAME];

impl Supported {
    /// The optional extensions to turn on.
    pub(super) fn extensions(&self) -> impl Iterator<Item = *const c_char> {
        let on = [self.unrestricted_depth_range, self.depth_clamp_control];
        let pairs = OPTIONAL.into_iter().zip(on);
        pairs.filter_map(|(name, on)| on.then_some(name.as_ptr()))
    }

    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        // SAFETY: physical belongs to instance and the list is returned by value.
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) };
        let ([unrestricted_depth_range, has_clamp], problem) = listed(extensions);
        if let Some(problem) = problem {
            eprintln!("{problem}");
        }
        let mut clamp = depth_clamp::Features::new(false);
        if has_clamp {
            let mut all = vk::PhysicalDeviceFeatures2::default().push_next(&mut clamp);
            // SAFETY: physical belongs to instance, which is for Vulkan 1.3. The device has the
            // chained structure's extension, and the structure lives through the call.
            unsafe { instance.get_physical_device_features2(physical, &mut all) };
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
            depth_clamp_control: has_clamp && clamp.is_on(),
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

/// Whether the device's list of extensions has each of `OPTIONAL`. A list that can't be read
/// counts as one without them, with one line for the log: only some PS5 draws need them, and
/// they stop by name. Device creation reads the list for nothing else.
fn listed(extensions: VkResult<Vec<vk::ExtensionProperties>>) -> ([bool; 2], Option<String>) {
    match extensions {
        Ok(all) => {
            let has = |name| {
                let mut names = all.iter().map(|it| it.extension_name_as_c_str());
                names.any(|it| it == Ok(name))
            };
            (OPTIONAL.map(has), None)
        }
        Err(error) => {
            let error = vk_error("device-extension enumeration", error);
            let [range, clamp] = OPTIONAL.map(CStr::to_string_lossy);
            let line = format!("{range} and {clamp} aren't used: {error}");
            ([false; 2], Some(line))
        }
    }
}

#[cfg(test)]
#[path = "tests/device_features.rs"]
mod tests;
