use ash::vk;

use super::Graphics;
use crate::constants::{COPY_FORMAT, ENTRY_POINT, SPIRV_MAGIC};
use crate::model::Error;
use crate::services::platform::context::vk_error;

impl Graphics<'_> {
    fn module(&self, spirv: &[u32], stage: &'static str) -> Result<vk::ShaderModule, Error> {
        if spirv.first().copied() != Some(SPIRV_MAGIC) {
            return Err(Error::Shader(format!("{stage} module has no SPIR-V magic")));
        }
        let info = vk::ShaderModuleCreateInfo::default().code(spirv);
        // SAFETY: the words are aligned and live through the call.
        unsafe { self.context.device.create_shader_module(&info, None) }
            .map_err(|error| vk_error("shader-module creation", error))
    }

    /// The descriptor set (one sampled image, one sampler, at the bindings the shader planned)
    /// and the pipeline that draws to the render target.
    pub(super) fn create_pipeline(&mut self) -> Result<vk::DescriptorSet, Error> {
        let context = self.context;
        let device = &context.device;
        let kinds = [
            (
                self.request.image_binding,
                vk::DescriptorType::SAMPLED_IMAGE,
            ),
            (self.request.sampler_binding, vk::DescriptorType::SAMPLER),
        ];
        let bindings = kinds.map(|(binding, kind)| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(binding)
                .descriptor_type(kind)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
        });
        let layout_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        // SAFETY: layout_info points at the live bindings array.
        self.descriptor_layout = unsafe { device.create_descriptor_set_layout(&layout_info, None) }
            .map_err(|error| vk_error("descriptor-set layout creation", error))?;
        let layouts = [self.descriptor_layout];
        let pipeline_layout_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        // SAFETY: the descriptor layout is live and belongs to this device.
        self.pipeline_layout =
            unsafe { device.create_pipeline_layout(&pipeline_layout_info, None) }
                .map_err(|error| vk_error("pipeline-layout creation", error))?;
        self.vertex = self.module(self.request.vertex, "vertex")?;
        self.pixel = self.module(self.request.pixel, "pixel")?;
        let stages = [
            (vk::ShaderStageFlags::VERTEX, self.vertex),
            (vk::ShaderStageFlags::FRAGMENT, self.pixel),
        ]
        .map(|(stage, module)| {
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .module(module)
                .name(ENTRY_POINT)
        });
        let extent = self.extent();
        let viewports = [vk::Viewport::default()
            .width(extent.width as f32)
            .height(extent.height as f32)
            .max_depth(1.0)];
        let scissors = [vk::Rect2D::default().extent(extent)];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewports(&viewports)
            .scissors(&scissors);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let attachments = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
        let formats = [COPY_FORMAT];
        let mut rendering =
            vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let info = [vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .layout(self.pipeline_layout)
            .push_next(&mut rendering)];
        let cache = context.pipeline_cache.handle();
        // SAFETY: every pointed-to state struct lives until the call returns; the modules and
        // layout are live; dynamic rendering was enabled at device creation.
        let pipelines = unsafe { device.create_graphics_pipelines(*cache, &info, None) }
            .map_err(|(_, error)| vk_error("graphics-pipeline creation", error))?;
        self.pipeline = pipelines
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("pipeline creation returned no pipeline".into()))?;
        self.create_descriptor_set(&kinds)
    }

    fn create_descriptor_set(
        &mut self,
        kinds: &[(u32, vk::DescriptorType); 2],
    ) -> Result<vk::DescriptorSet, Error> {
        let context = self.context;
        let device = &context.device;
        let sizes = kinds.map(|(_, kind)| {
            vk::DescriptorPoolSize::default()
                .ty(kind)
                .descriptor_count(1)
        });
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);
        // SAFETY: pool_info points at the live sizes array.
        self.descriptor_pool = unsafe { device.create_descriptor_pool(&pool_info, None) }
            .map_err(|error| vk_error("descriptor-pool creation", error))?;
        let layouts = [self.descriptor_layout];
        let allocation = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.descriptor_pool)
            .set_layouts(&layouts);
        // SAFETY: the pool and layout are live and owned by this device.
        let sets = unsafe { device.allocate_descriptor_sets(&allocation) }
            .map_err(|error| vk_error("descriptor-set allocation", error))?;
        let set = sets
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("descriptor allocation returned no set".into()))?;
        let image = [vk::DescriptorImageInfo::default()
            .image_view(self.source_view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let sampler = [vk::DescriptorImageInfo::default().sampler(self.sampler)];
        let writes = [(kinds[0], &image), (kinds[1], &sampler)].map(|((binding, kind), info)| {
            vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(binding)
                .descriptor_type(kind)
                .image_info(info)
        });
        // SAFETY: the set, view and sampler are live; the info arrays outlive the call.
        unsafe { device.update_descriptor_sets(&writes, &[]) };
        Ok(set)
    }
}
