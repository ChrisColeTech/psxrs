//! The optional device extensions: which the device lists, and the features of the ones that
//! have a feature, chained to the device's creation when supported.

use std::ffi::{CStr, c_char};

use ash::prelude::VkResult;
use ash::vk;

use super::context::vk_error;
use super::depth_clamp;
use super::device_features::Supported;
use super::extras::DerivativesFeatures;
use super::subgroups;

/// How many optional extensions there are.
pub(super) const COUNT: usize = 8;

/// The extensions that only some devices have, in the order that `listed` answers.
pub(super) const OPTIONAL: [&CStr; COUNT] = [
    ash::ext::depth_range_unrestricted::NAME,
    depth_clamp::NAME,
    ash::ext::robustness2::NAME,
    ash::khr::maintenance5::NAME,
    ash::khr::fragment_shader_barycentric::NAME,
    ash::ext::external_memory_host::NAME,
    ash::ext::mesh_shader::NAME,
    ash::ext::attachment_feedback_loop_layout::NAME,
];

/// The features of optional extensions that are turned on when the device is made.
pub(super) struct Chained {
    clamp: depth_clamp::Features,
    robust: vk::PhysicalDeviceRobustness2FeaturesEXT<'static>,
    alpha: vk::PhysicalDeviceMaintenance5FeaturesKHR<'static>,
    barycentric: vk::PhysicalDeviceFragmentShaderBarycentricFeaturesKHR<'static>,
    /// `bufferDeviceAddress`, for guest memory read by address (`guest_imports.rs`), and the
    /// arrays of images a bindless table needs (`Supported::image_tables`, `kept_tables`).
    addresses: vk::PhysicalDeviceVulkan12Features<'static>,
    /// Mesh programs, for fast-launch draws (`mesh.rs`).
    mesh: vk::PhysicalDeviceMeshShaderFeaturesEXT<'static>,
    /// A target in a kept table drawn into and sampled at once (`table_targets.rs`).
    feedback: vk::PhysicalDeviceAttachmentFeedbackLoopLayoutFeaturesEXT<'static>,
    /// Maximal reconvergence, for a wave's OR over its lanes (`subgroups.rs`).
    reconvergence: vk::PhysicalDeviceShaderMaximalReconvergenceFeaturesKHR<'static>,
    /// Derivatives in a compute stage (`extras.rs`).
    derivatives: DerivativesFeatures,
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
            addresses: vk::PhysicalDeviceVulkan12Features::default()
                .buffer_device_address(true)
                .timeline_semaphore(true),
            mesh: vk::PhysicalDeviceMeshShaderFeaturesEXT::default().mesh_shader(true),
            feedback: vk::PhysicalDeviceAttachmentFeedbackLoopLayoutFeaturesEXT::default()
                .attachment_feedback_loop_layout(true),
            reconvergence: vk::PhysicalDeviceShaderMaximalReconvergenceFeaturesKHR::default()
                .shader_maximal_reconvergence(true),
            derivatives: DerivativesFeatures::new(true),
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
        // Each feature on only where it is supported (`all_on` turned them all on).
        let on = |it: bool| vk::Bool32::from(it);
        self.robust.robust_buffer_access2 = on(supported.robust_buffers);
        self.robust.null_descriptor = on(supported.image_tables);
        if supported.robust_buffers || supported.image_tables {
            info = info.push_next(&mut self.robust);
        }
        if supported.alpha_targets {
            info = info.push_next(&mut self.alpha);
        }
        if supported.barycentric {
            info = info.push_next(&mut self.barycentric);
        }
        self.addresses.buffer_device_address = on(supported.guest_addresses);
        self.addresses.runtime_descriptor_array = on(supported.image_tables);
        self.addresses
            .shader_sampled_image_array_non_uniform_indexing = on(supported.image_tables);
        let kept = supported.kept_tables.is_some();
        self.addresses
            .descriptor_binding_sampled_image_update_after_bind = on(kept);
        self.addresses.descriptor_binding_partially_bound = on(kept);
        // Always: the timeline the stream's submissions are chained on is a Vulkan 1.2 core
        // feature every device has (`queue.rs`).
        info = info.push_next(&mut self.addresses);
        if supported.mesh.is_some() {
            info = info.push_next(&mut self.mesh);
        }
        if supported.feedback_loop {
            info = info.push_next(&mut self.feedback);
        }
        if supported.reductions {
            info = info.push_next(&mut self.reconvergence);
        }
        if supported.extras.compute_derivatives {
            info = info.push_next(&mut self.derivatives);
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
            self.robust_buffers || self.image_tables,
            self.alpha_targets,
            self.barycentric,
            self.guest_addresses,
            self.mesh.is_some(),
            self.feedback_loop,
        ];
        let pairs = OPTIONAL.into_iter().zip(on);
        let optional = pairs.filter_map(|(name, on)| on.then_some(name.as_ptr()));
        let reductions = subgroups::reduction_names(self.reductions);
        optional.chain(reductions).chain(self.extras.names())
    }

    /// The features to turn on: the ones every device must have, and these.
    pub(super) fn features(&self) -> vk::PhysicalDeviceFeatures {
        vk::PhysicalDeviceFeatures::default()
            .depth_clamp(true)
            .depth_bias_clamp(true)
            .robust_buffer_access(self.robust_buffers)
            .sampler_anisotropy(self.anisotropic)
            .texture_compression_bc(true)
            .geometry_shader(self.rectangles)
            .pipeline_statistics_query(self.rectangles)
            .occlusion_query_precise(self.exact_samples)
            .shader_storage_image_write_without_format(self.storage_without_format)
            .shader_storage_image_read_without_format(self.storage_read_without_format)
            .independent_blend(self.independent_blend)
            .dual_src_blend(self.dual_source_blend)
            .shader_float64(self.doubles)
            .fragment_stores_and_atomics(self.stores[0])
            .vertex_pipeline_stores_and_atomics(self.stores[1])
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
