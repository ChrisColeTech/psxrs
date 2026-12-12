//! Push descriptors (`VK_KHR_push_descriptor`, a draw's last stage set pushed rather than
//! allocated: `render/push_sets.rs`), and two optional device extensions that a module or a
//! pipeline may ask for: derivatives in a
//! compute stage (`VK_KHR_compute_shader_derivatives`, for an `image_sample` with an implicit
//! level outside a pixel program: the module declares `ComputeDerivativeGroupLinearKHR` and its
//! entry point `DerivativeGroupLinearKHR`, docs/waves/RDNA.md "WP5 spec"), and conservative
//! rasterization (`VK_EXT_conservative_rasterization`, `PA_SC_CONSERVATIVE_RASTERIZATION_CNTL`
//! `0x6001`: a triangle covers every pixel it touches). A device without one is still used;
//! the module or draw that needs it is refused by name.
//!
//! reference-matched: AnyPS5 `Execution/src/VulkanDevice.cpp:2047-2052` (conservative
//! rasterization needs at most 1/256 pixel of overestimation and degenerate triangles
//! rasterized) and `SpirvModuleSetup.cpp:495-497,582-583` (the compute derivatives).

use std::ffi::{CStr, c_char, c_void};

use ash::{Instance, vk};

/// `VK_KHR_compute_shader_derivatives`; ash has only the NV version of its feature struct.
pub(super) const DERIVATIVES: &CStr = c"VK_KHR_compute_shader_derivatives";
const CONSERVATIVE: &CStr = ash::ext::conservative_rasterization::NAME;
const PUSH: &CStr = ash::khr::push_descriptor::NAME;
/// The most a device may overestimate by: the title's pixels are the console's, which is at
/// most this much (AnyPS5 `VulkanDevice.cpp:2049`).
const OVERESTIMATE_LIMIT: f32 = 1.0 / 256.0;
/// `VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_COMPUTE_SHADER_DERIVATIVES_FEATURES_KHR`, which the KHR
/// extension took over from the NV one (`1000201000`; the KHR properties are `1000511000`).
const FEATURES_TYPE: i32 = 1_000_201_000;

/// `VkPhysicalDeviceComputeShaderDerivativesFeaturesKHR`.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct DerivativesFeatures {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    quads: vk::Bool32,
    linear: vk::Bool32,
}

impl DerivativesFeatures {
    pub(super) fn new(on: bool) -> Self {
        Self {
            s_type: <Self as vk::TaggedStructure>::STRUCTURE_TYPE,
            p_next: std::ptr::null_mut(),
            quads: on.into(),
            linear: on.into(),
        }
    }
}

// SAFETY: the layout is the registry's, a structure type, a next pointer and two booleans; the
// pointer is null or set by `push_next`, and nothing here is shared between threads while
// the device is made.
unsafe impl vk::TaggedStructure for DerivativesFeatures {
    const STRUCTURE_TYPE: vk::StructureType = vk::StructureType::from_raw(FEATURES_TYPE);
}
// SAFETY: as above; the structure extends both.
unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for DerivativesFeatures {}
// SAFETY: as above.
unsafe impl vk::ExtendsDeviceCreateInfo for DerivativesFeatures {}
// SAFETY: plain data; `p_next` is only used while the device is being made.
unsafe impl Send for DerivativesFeatures {}
// SAFETY: as above.
unsafe impl Sync for DerivativesFeatures {}

/// Which of the two the device has and the features are on for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Extras {
    /// A compute module may take derivatives of its quad's lanes (the linear group mode).
    pub compute_derivatives: bool,
    /// A triangle may be rasterized conservatively, as the console's does (overestimating by
    /// no more than 1/256 pixel, degenerate triangles drawn).
    pub conservative_raster: bool,
    /// The most descriptors a pushed set holds (`VK_KHR_push_descriptor`, on); 0 without it:
    /// each draw's sets are then all allocated (`render/push_sets.rs`).
    pub push_most: u32,
}

impl Extras {
    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        // SAFETY: physical belongs to instance and the list is returned by value.
        let Ok(listed) = (unsafe { instance.enumerate_device_extension_properties(physical) })
        else {
            return Self::none();
        };
        let has = |name: &CStr| {
            let mut names = listed.iter().map(|it| it.extension_name_as_c_str());
            names.any(|it| it == Ok(name))
        };
        let mut features = DerivativesFeatures::new(false);
        let mut all = vk::PhysicalDeviceFeatures2::default();
        let derivatives = has(DERIVATIVES);
        if derivatives {
            all = all.push_next(&mut features);
        }
        // SAFETY: physical belongs to instance, which is for Vulkan 1.3; the device has the
        // chained structure's extension, and the structure lives through the call.
        unsafe { instance.get_physical_device_features2(physical, &mut all) };
        let mut limits = vk::PhysicalDeviceConservativeRasterizationPropertiesEXT::default();
        let mut properties = vk::PhysicalDeviceProperties2::default();
        let conservative = has(CONSERVATIVE);
        if conservative {
            properties = properties.push_next(&mut limits);
        }
        let mut push = vk::PhysicalDevicePushDescriptorPropertiesKHR::default();
        let pushes = has(PUSH);
        if pushes {
            properties = properties.push_next(&mut push);
        }
        // SAFETY: as above, for the properties.
        unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
        Self {
            compute_derivatives: derivatives && features.linear == vk::TRUE,
            conservative_raster: conservative
                && limits.primitive_overestimation_size <= OVERESTIMATE_LIMIT
                && limits.degenerate_triangles_rasterized == vk::TRUE,
            push_most: if pushes { push.max_push_descriptors } else { 0 },
        }
    }

    /// Refuses by name a draw that needs conservative rasterization on a device without it.
    pub(crate) fn require_conservative(&self) -> Result<(), crate::model::Error> {
        let what = "conservative rasterization, without VK_EXT_conservative_rasterization";
        match self.conservative_raster {
            true => Ok(()),
            false => Err(crate::model::Error::Unsupported(what.to_owned())),
        }
    }

    fn none() -> Self {
        Self {
            compute_derivatives: false,
            conservative_raster: false,
            push_most: 0,
        }
    }

    /// The names of the extensions to turn on.
    pub(super) fn names(&self) -> impl Iterator<Item = *const c_char> {
        let pairs = [
            (self.compute_derivatives, DERIVATIVES),
            (self.conservative_raster, CONSERVATIVE),
            (self.push_most > 0, PUSH),
        ];
        pairs
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name.as_ptr()))
    }
}

#[cfg(test)]
#[path = "tests/extras.rs"]
mod tests;
