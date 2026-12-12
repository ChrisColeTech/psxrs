//! What the device can do that a draw may need and that not every device has. A device without
//! it is still used, and the draw that needs it is refused or drawn another way.

use ash::{Instance, vk};

use super::depth_clamp;
use super::device_extensions::{Chained, listed};
use super::extras::Extras;
use super::mesh::MeshLimits;
use super::subgroups;
use super::table_limits::TableLimits;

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
    /// Colour targets blended each its own way (`independentBlend`, on); else refused by name.
    pub independent_blend: bool,
    /// A second source colour in target 0's blend (`dualSrcBlend`, on); else refused by name.
    pub dual_source_blend: bool,
    /// `VK_FORMAT_A8_UNORM_KHR` (`VK_KHR_maintenance5` and its feature, both turned on): a
    /// one-channel target in the reversed alternate order stores the program's alpha
    /// (`renderer/formats.rs`). Without it, such a target is refused by name.
    pub alpha_targets: bool,
    /// A pixel module may read each vertex's attribute words and the barycentric weights
    /// (`VK_KHR_fragment_shader_barycentric` and its feature, both on): 16-bit interpolation
    /// needs it, and a draw with such a module is refused by name without it.
    pub barycentric: bool,
    /// Guest memory may be imported and read by address (`VK_EXT_external_memory_host` and
    /// `bufferDeviceAddress`, both on): a dispatch that reads through pointers in VGPRs needs
    /// it (`guest_imports.rs`), and is refused by name without it.
    pub guest_addresses: bool,
    /// Subgroups of exactly 32 invocations with ballots and shuffles, in compute and pixel
    /// stages: the modules read another lane of a wave of 32 as an invocation of the subgroup
    /// (`shader::translate::dpp`). A module that does is refused by name without it.
    pub subgroups_of_32: bool,
    /// A wave's OR over its lanes as one subgroup operation, with maximal reconvergence
    /// (`subgroups.rs`): a module with one is refused by name without it.
    pub reductions: bool,
    /// Arrays of sampled images indexed per invocation, with null descriptors in them
    /// (`runtimeDescriptorArray`, `shaderSampledImageArrayNonUniformIndexing`, robustness2's
    /// `nullDescriptor`, all on): a bindless table of T#s needs it (`TableImageResource`), and
    /// a draw with one is refused by name without it.
    pub image_tables: bool,
    /// Mesh programs and their workgroup limits (`VK_EXT_mesh_shader` and its `meshShader`,
    /// both on): a fast-launch draw needs them (`mesh.rs`), and is refused by name without.
    pub mesh: Option<MeshLimits>,
    /// Bindless tables kept as sets of their own (`table_limits.rs`), with `image_tables`; a
    /// draw with a table is refused by name without.
    pub kept_tables: Option<TableLimits>,
    /// `VK_EXT_attachment_feedback_loop_layout`, on: targets in kept tables (`table_targets.rs`).
    pub feedback_loop: bool,
    /// Compute derivatives and conservative rasterization (`extras.rs`).
    pub extras: Extras,
    /// SPIR-V doubles (`shaderFloat64`, on): a lane module translates gfx7's binary64 forms
    /// to them (docs/waves/FLWIN-STALL.md item 1); without it they take the wave model.
    pub doubles: bool,
    /// A pixel program stores to images and buffers, and does atomics on them
    /// (`fragmentStoresAndAtomics`, on where supported); a vertex-pipeline one the same
    /// (`vertexPipelineStoresAndAtomics`). Without them such a module is invalid there.
    pub stores: [bool; 2],
}

impl Supported {
    /// The optional features to chain to the device's creation, all on.
    pub(super) fn chained() -> Chained {
        Chained::all_on()
    }

    pub(super) fn query(instance: &Instance, physical: vk::PhysicalDevice) -> Self {
        // SAFETY: physical belongs to instance and the list is returned by value.
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) };
        let (listed, problem) = listed(extensions);
        let [
            unrestricted_depth_range,
            has_clamp,
            has_robust,
            has_alpha,
            has_barycentric,
            has_host,
            has_mesh,
            has_feedback,
        ] = listed;
        if let Some(problem) = problem {
            eprintln!("{problem}");
        }
        let mut clamp = depth_clamp::Features::new(false);
        let mut robust = vk::PhysicalDeviceRobustness2FeaturesEXT::default();
        let mut alpha = vk::PhysicalDeviceMaintenance5FeaturesKHR::default();
        let mut barycentric = vk::PhysicalDeviceFragmentShaderBarycentricFeaturesKHR::default();
        let mut vulkan12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut all = vk::PhysicalDeviceFeatures2::default().push_next(&mut vulkan12);
        if has_clamp {
            all = all.push_next(&mut clamp);
        }
        if has_robust {
            all = all.push_next(&mut robust);
        }
        if has_alpha {
            all = all.push_next(&mut alpha);
        }
        if has_barycentric {
            all = all.push_next(&mut barycentric);
        }
        let mut mesh = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
        if has_mesh {
            all = all.push_next(&mut mesh);
        }
        let mut feedback = vk::PhysicalDeviceAttachmentFeedbackLoopLayoutFeaturesEXT::default();
        if has_feedback {
            all = all.push_next(&mut feedback);
        }
        // SAFETY: physical belongs to instance, which is for Vulkan 1.3. The device has each
        // chained structure's extension, and the structures live through the call.
        unsafe { instance.get_physical_device_features2(physical, &mut all) };
        // SAFETY: physical belongs to instance and the features are returned by value.
        let features = unsafe { instance.get_physical_device_features(physical) };
        let on = |feature: vk::Bool32| feature == vk::TRUE;
        let mut floats = vk::PhysicalDeviceFloatControlsProperties::default();
        let mut subgroups = vk::PhysicalDeviceSubgroupProperties::default();
        let mut indexing = vk::PhysicalDeviceDescriptorIndexingProperties::default();
        let mut properties = vk::PhysicalDeviceProperties2::default()
            .push_next(&mut floats)
            .push_next(&mut subgroups)
            .push_next(&mut indexing);
        let mut mesh_limits = vk::PhysicalDeviceMeshShaderPropertiesEXT::default();
        if has_mesh {
            properties = properties.push_next(&mut mesh_limits);
        }
        // SAFETY: physical belongs to instance, which is for Vulkan 1.3, and the chained
        // structures live through the call; the mesh one only where the device has it.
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
            independent_blend: on(features.independent_blend),
            dual_source_blend: on(features.dual_src_blend),
            alpha_targets: has_alpha && on(alpha.maintenance5),
            barycentric: has_barycentric && on(barycentric.fragment_shader_barycentric),
            guest_addresses: has_host && on(vulkan12.buffer_device_address),
            subgroups_of_32: subgroups::of_32(&subgroups),
            reductions: subgroups::reductions(instance, physical, &subgroups),
            image_tables: has_robust
                && on(robust.null_descriptor)
                && on(vulkan12.runtime_descriptor_array)
                && on(vulkan12.shader_sampled_image_array_non_uniform_indexing),
            mesh: (has_mesh && on(mesh.mesh_shader)).then(|| MeshLimits::of(&mesh_limits)),
            kept_tables: TableLimits::of(&vulkan12, &indexing),
            feedback_loop: has_feedback && on(feedback.attachment_feedback_loop_layout),
            extras: Extras::query(instance, physical),
            doubles: on(features.shader_float64),
            stores: [
                features.fragment_stores_and_atomics,
                features.vertex_pipeline_stores_and_atomics,
            ]
            .map(on),
        }
    }
}

#[cfg(test)]
#[path = "tests/device_features.rs"]
mod tests;
