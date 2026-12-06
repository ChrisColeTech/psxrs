//! The optional device extensions: which the device lists, and the features of the ones that
//! have a feature, chained to the device's creation when supported.

use std::ffi::CStr;

use ash::prelude::VkResult;
use ash::vk;

use super::context::vk_error;
use super::depth_clamp;
use super::device_features::Supported;

/// How many optional extensions there are.
pub(super) const COUNT: usize = 6;

/// The extensions that only some devices have, in the order that `listed` answers.
pub(super) const OPTIONAL: [&CStr; COUNT] = [
    ash::ext::depth_range_unrestricted::NAME,
    depth_clamp::NAME,
    ash::ext::robustness2::NAME,
    ash::khr::maintenance5::NAME,
    ash::khr::fragment_shader_barycentric::NAME,
    ash::ext::external_memory_host::NAME,
];

/// The features of optional extensions that are turned on when the device is made.
pub(super) struct Chained {
    clamp: depth_clamp::Features,
    robust: vk::PhysicalDeviceRobustness2FeaturesEXT<'static>,
    alpha: vk::PhysicalDeviceMaintenance5FeaturesKHR<'static>,
    barycentric: vk::PhysicalDeviceFragmentShaderBarycentricFeaturesKHR<'static>,
    /// `bufferDeviceAddress`, for guest memory read by address (`guest_imports.rs`).
    addresses: vk::PhysicalDeviceVulkan12Features<'static>,
}

impl Chained {
    /// Every feature on; `chain` adds only the supported ones.
    pub fn all_on() -> Self {
        Self {
            clamp: depth_clamp::Features::new(true),
            robust: vk::PhysicalDeviceRobustness2FeaturesEXT::default().robust_buffer_access2(true),
            alpha: vk::PhysicalDeviceMaintenance5FeaturesKHR::default().maintenance5(true),
            barycentric: vk::PhysicalDeviceFragmentShaderBarycentricFeaturesKHR::default()
                .fragment_shader_barycentric(true),
            addresses: vk::PhysicalDeviceVulkan12Features::default().buffer_device_address(true),
        }
    }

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
        if supported.barycentric {
            info = info.push_next(&mut self.barycentric);
        }
        if supported.guest_addresses {
            info = info.push_next(&mut self.addresses);
        }
        info
    }
}

/// Whether the device's list of extensions has each of `OPTIONAL`. A list that can't be read
/// counts as one without them, with one line for the log: only some draws need them, and they
/// stop by name. Device creation reads the list for nothing else.
pub(super) fn listed(
    extensions: VkResult<Vec<vk::ExtensionProperties>>,
) -> ([bool; COUNT], Option<String>) {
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
            let names = OPTIONAL.map(CStr::to_string_lossy).join(", ");
            let line = format!("{names} aren't used: {error}");
            ([false; COUNT], Some(line))
        }
    }
}
