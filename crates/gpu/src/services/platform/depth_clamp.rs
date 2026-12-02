//! `VK_EXT_depth_clamp_control`: the range that depth is clamped to, apart from the viewport's.
//! ash 0.38.0 is made from Vulkan 1.3.281, which doesn't have it. These are its structures as
//! in `vulkan_core.h` of Vulkan-Headers v1.4.309 (`VK_HEADER_VERSION` 309, lines 1213-1214,
//! 19814-19818, 19864-19867 and 21247-21260). The tests check their layouts.

use std::ffi::{CStr, c_void};
use std::marker::PhantomData;

use ash::vk;

/// `VK_EXT_DEPTH_CLAMP_CONTROL_EXTENSION_NAME`.
pub(super) const NAME: &CStr = c"VK_EXT_depth_clamp_control";
/// `VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DEPTH_CLAMP_CONTROL_FEATURES_EXT`.
const FEATURES: vk::StructureType = vk::StructureType::from_raw(1_000_582_000);
/// `VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_DEPTH_CLAMP_CONTROL_CREATE_INFO_EXT`.
const CREATE_INFO: vk::StructureType = vk::StructureType::from_raw(1_000_582_001);
/// `VK_DEPTH_CLAMP_MODE_USER_DEFINED_RANGE_EXT`. An enum is 32 bits.
const USER_DEFINED_RANGE: i32 = 1;

/// `VkPhysicalDeviceDepthClampControlFeaturesEXT`.
#[repr(C)]
pub(super) struct Features {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    depth_clamp_control: vk::Bool32,
}

// SAFETY: the structure starts with its type and the next pointer, has the header's layout, and
// extends `VkPhysicalDeviceFeatures2`. It is only chained on a device with the extension.
unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for Features {}
// SAFETY: as above. The header lets it extend `VkDeviceCreateInfo` too.
unsafe impl vk::ExtendsDeviceCreateInfo for Features {}

impl Features {
    /// With the feature on or off. A query for it sets the answer.
    pub fn new(on: bool) -> Self {
        Self {
            s_type: FEATURES,
            p_next: std::ptr::null_mut(),
            depth_clamp_control: on.into(),
        }
    }

    pub fn is_on(&self) -> bool {
        self.depth_clamp_control == vk::TRUE
    }
}

/// `VkDepthClampRangeEXT`. The least may not be above the greatest.
#[repr(C)]
pub(super) struct Range {
    least: f32,
    greatest: f32,
}

impl Range {
    /// From the bits of the least and the greatest depth.
    pub fn new(bits: [u32; 2]) -> Self {
        let [least, greatest] = bits.map(f32::from_bits);
        Self { least, greatest }
    }
}

/// `VkPipelineViewportDepthClampControlCreateInfoEXT`, always with a range of its own.
#[repr(C)]
pub(super) struct ClampInfo<'a> {
    s_type: vk::StructureType,
    p_next: *const c_void,
    mode: i32,
    range: *const Range,
    borrowed: PhantomData<&'a Range>,
}

// SAFETY: the structure starts with its type and the next pointer, has the header's layout, and
// extends `VkPipelineViewportStateCreateInfo`. Its range lives as long as it does. It is only
// chained on a device with the extension and the feature on.
unsafe impl vk::ExtendsPipelineViewportStateCreateInfo for ClampInfo<'_> {}

impl<'a> ClampInfo<'a> {
    pub fn new(range: &'a Range) -> Self {
        Self {
            s_type: CREATE_INFO,
            p_next: std::ptr::null(),
            mode: USER_DEFINED_RANGE,
            range,
            borrowed: PhantomData,
        }
    }
}

#[cfg(test)]
#[path = "tests/depth_clamp.rs"]
mod tests;
