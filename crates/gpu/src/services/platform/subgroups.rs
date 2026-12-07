//! The device's subgroups as the modules use them: a wave of 32 is one subgroup, lane for
//! invocation (`shader::translate::dpp`), and a wave's OR over its lanes is one
//! `OpGroupNonUniformBitwiseOr` in a module that declares maximal reconvergence
//! (`shader::translate::gfx10::lanes::reduce`), which needs `VK_KHR_shader_maximal_reconvergence`
//! (and `VK_KHR_shader_subgroup_uniform_control_flow`, which it requires) with its feature on.

use std::ffi::{CStr, c_char};

use ash::{Instance, vk};

/// The lanes of a wave of 32, one subgroup on the device.
const WAVE: u32 = 32;

/// The extensions a module with a reduction needs, both turned on when the device has them.
pub(super) const REDUCTION_EXTENSIONS: [&CStr; 2] = [
    ash::khr::shader_subgroup_uniform_control_flow::NAME,
    ash::khr::shader_maximal_reconvergence::NAME,
];

/// Subgroups of exactly 32 invocations with ballots and shuffles, in compute and pixel stages.
pub(super) fn of_32(subgroups: &vk::PhysicalDeviceSubgroupProperties) -> bool {
    let stages = vk::ShaderStageFlags::COMPUTE | vk::ShaderStageFlags::FRAGMENT;
    let operations = vk::SubgroupFeatureFlags::BASIC
        | vk::SubgroupFeatureFlags::BALLOT
        | vk::SubgroupFeatureFlags::SHUFFLE;
    subgroups.subgroup_size == WAVE
        && subgroups.supported_stages.contains(stages)
        && subgroups.supported_operations.contains(operations)
}

/// Whether the device has subgroups of 32 with arithmetic and votes, both extensions, and maximal
/// reconvergence. A list of extensions that can't be read counts as one without them.
pub(super) fn reductions(
    instance: &Instance,
    physical: vk::PhysicalDevice,
    subgroups: &vk::PhysicalDeviceSubgroupProperties,
) -> bool {
    // `OpGroupNonUniformAny` (vote) guards the scalars that follow the wave.
    let needed = vk::SubgroupFeatureFlags::ARITHMETIC | vk::SubgroupFeatureFlags::VOTE;
    let arithmetic = subgroups.supported_operations.contains(needed);
    if !of_32(subgroups) || !arithmetic {
        return false;
    }
    // SAFETY: physical belongs to instance and the list is returned by value.
    let Ok(extensions) = (unsafe { instance.enumerate_device_extension_properties(physical) })
    else {
        return false;
    };
    let has = |name: &CStr| {
        let mut names = extensions.iter().map(|it| it.extension_name_as_c_str());
        names.any(|it| it == Ok(name))
    };
    if !REDUCTION_EXTENSIONS.iter().all(|name| has(name)) {
        return false;
    }
    let mut feature = vk::PhysicalDeviceShaderMaximalReconvergenceFeaturesKHR::default();
    let mut all = vk::PhysicalDeviceFeatures2::default().push_next(&mut feature);
    // SAFETY: physical belongs to instance, which is for Vulkan 1.3; the device has the
    // chained structure's extension, and the structure lives through the call.
    unsafe { instance.get_physical_device_features2(physical, &mut all) };
    feature.shader_maximal_reconvergence == vk::TRUE
}

/// The reduction extensions' names, when they are to be turned on.
pub(super) fn reduction_names(on: bool) -> impl Iterator<Item = *const c_char> {
    REDUCTION_EXTENSIONS
        .into_iter()
        .filter(move |_| on)
        .map(CStr::as_ptr)
}
