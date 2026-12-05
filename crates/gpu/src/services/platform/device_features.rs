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
    /// A read past a bound buffer's range reads 0, as the console's past a V#'s records
    /// (docs/waves/READS.md, W-STREAMS): the device has `VK_EXT_robustness2`'s
    /// `robustBufferAccess2` and the core `robustBufferAccess` it needs, and both are turned on.
    /// Without it, a draw that fetches past its records is refused by name.
    pub robust_buffers: bool,
    /// A storage image is written without a format in the module, which takes the bound
    /// view's (`shaderStorageImageWriteWithoutFormat`). A dispatch that stores to an image
    /// needs it, and is refused by name without it.
    pub storage_without_format: bool,
    /// A storage image is read the same way (`shaderStorageImageReadWithoutFormat`): a
    /// dispatch that reads an image it also stores to needs it, and is refused by name without.
    pub storage_read_without_format: bool,
    /// `VK_FORMAT_A8_UNORM_KHR` (`VK_KHR_maintenance5` and its feature, both turned on): a
    /// one-channel target in the reversed alternate order stores the program's alpha
    /// (`renderer/formats.rs`). Without it, such a target is refused by name.
    pub alpha_targets: bool,
}

/// The extensions that only some devices have, in the order that `listed` answers.
const OPTIONAL: [&CStr; 4] = [
    ash::ext::depth_range_unrestricted::NAME,
    depth_clamp::NAME,
    ash::ext::robustness2::NAME,
    ash::khr::maintenance5::NAME,
];

/// The features of optional extensions that are turned on when the device is made.
pub(super) struct Chained {
    clamp: depth_clamp::Features,
    robust: vk::PhysicalDeviceRobustness2FeaturesEXT<'static>,
    alpha: vk::PhysicalDeviceMaintenance5FeaturesKHR<'static>,
}

impl Chained {
    /// `info` with each supported one chained to it.
    pub fn chain<'a>(
        &'a mut self,
        supported: &Supported,
        mut info: vk::DeviceCreateInfo<'a>,
    ) -> vk::DeviceCreateInfo<'a> {
        if supported.depth_clamp_control {
            info = info.push_next(&mut self.clamp);
        }
        if supported.robust_buffers {
            info = info.push_next(&mut self.robust);
        }
        if supported.alpha_targets {
            info = info.push_next(&mut self.alpha);
        }
        info
    }
}

impl Supported {
    /// The optional extensions to turn on.
    pub(super) fn extensions(&self) -> impl Iterator<Item = *const c_char> {
        let on = [
            self.unrestricted_depth_range,
            self.depth_clamp_control,
            self.robust_buffers,
            self.alpha_targets,
        ];
        let pairs = OPTIONAL.into_iter().zip(on);
        pairs.filter_map(|(name, on)| on.then_some(name.as_ptr()))
    }

    /// The optional features to chain to the device's creation, all on.
    pub(super) fn chained() -> Chained {
        Chained {
            clamp: depth_clamp::Features::new(true),
            robust: vk::PhysicalDeviceRobustness2FeaturesEXT::default().robust_buffer_access2(true),
            alpha: vk::PhysicalDeviceMaintenance5FeaturesKHR::default().maintenance5(true),
        }
    }

    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        // SAFETY: physical belongs to instance and the list is returned by value.
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) };
        let ([unrestricted_depth_range, has_clamp, has_robust, has_alpha], problem) =
            listed(extensions);
        if let Some(problem) = problem {
            eprintln!("{problem}");
        }
        let mut clamp = depth_clamp::Features::new(false);
        let mut robust = vk::PhysicalDeviceRobustness2FeaturesEXT::default();
        let mut alpha = vk::PhysicalDeviceMaintenance5FeaturesKHR::default();
        let mut all = vk::PhysicalDeviceFeatures2::default();
        if has_clamp {
            all = all.push_next(&mut clamp);
        }
        if has_robust {
            all = all.push_next(&mut robust);
        }
        if has_alpha {
            all = all.push_next(&mut alpha);
        }
        // SAFETY: physical belongs to instance, which is for Vulkan 1.3. The device has each
        // chained structure's extension, and the structures live through the call.
        unsafe { instance.get_physical_device_features2(physical, &mut all) };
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
            robust_buffers: has_robust
                && on(robust.robust_buffer_access2)
                && on(features.robust_buffer_access),
            anisotropic: on(features.sampler_anisotropy),
            rectangles: on(features.geometry_shader) && on(features.pipeline_statistics_query),
            exact_samples: on(features.occlusion_query_precise),
            storage_without_format: on(features.shader_storage_image_write_without_format),
            storage_read_without_format: on(features.shader_storage_image_read_without_format),
            alpha_targets: has_alpha && on(alpha.maintenance5),
        }
    }

    /// The features to turn on: the ones every device must have, and these.
    pub(super) fn features(&self) -> vk::PhysicalDeviceFeatures {
        vk::PhysicalDeviceFeatures::default()
            .depth_clamp(true)
            .robust_buffer_access(self.robust_buffers)
            .sampler_anisotropy(self.anisotropic)
            .texture_compression_bc(true)
            .geometry_shader(self.rectangles)
            .pipeline_statistics_query(self.rectangles)
            .occlusion_query_precise(self.exact_samples)
            .shader_storage_image_write_without_format(self.storage_without_format)
            .shader_storage_image_read_without_format(self.storage_read_without_format)
    }
}

/// Whether the device's list of extensions has each of `OPTIONAL`. A list that can't be read
/// counts as one without them, with one line for the log: only some draws need them, and they
/// stop by name. Device creation reads the list for nothing else.
fn listed(extensions: VkResult<Vec<vk::ExtensionProperties>>) -> ([bool; 4], Option<String>) {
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
            let [range, clamp, robust, alpha] = OPTIONAL.map(CStr::to_string_lossy);
            let line = format!("{range}, {clamp}, {robust} and {alpha} aren't used: {error}");
            ([false; 4], Some(line))
        }
    }
}

#[cfg(test)]
#[path = "tests/device_features.rs"]
mod tests;
