use ash::vk;

use super::context::vk_error;
use super::state::State;
use crate::constants::{ENTRY_POINT, OUTPUT_BYTES};
use crate::model::Error;

impl State<'_> {
    pub fn create_pipeline(&mut self, spirv: &[u32]) -> Result<vk::DescriptorSet, Error> {
        if spirv.first().copied() != Some(0x0723_0203) {
            return Err(Error::Shader("module has no SPIR-V magic".into()));
        }
        let binding = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::COMPUTE)];
        let layout_info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&binding);
        // SAFETY: layout_info points to a live binding array.
        self.descriptor_layout = unsafe {
            self.context
                .device
                .create_descriptor_set_layout(&layout_info, None)
        }
        .map_err(|error| vk_error("descriptor-set layout creation", error))?;
        let layouts = [self.descriptor_layout];
        let pipeline_layout_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        // SAFETY: descriptor layout is live and belongs to this device.
        self.pipeline_layout = unsafe {
            self.context
                .device
                .create_pipeline_layout(&pipeline_layout_info, None)
        }
        .map_err(|error| vk_error("pipeline-layout creation", error))?;

        let shader_info = vk::ShaderModuleCreateInfo::default().code(spirv);
        // SAFETY: SPIR-V words are aligned and remain live through the call.
        self.shader = unsafe { self.context.device.create_shader_module(&shader_info, None) }
            .map_err(|error| vk_error("shader-module creation", error))?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(self.shader)
            .name(ENTRY_POINT);
        let compute = [vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(self.pipeline_layout)];
        // SAFETY: shader and pipeline layout are live; no derivative pipeline is used.
        let pipelines = unsafe {
            self.context.device.create_compute_pipelines(
                *self.context.pipeline_cache.handle(),
                &compute,
                None,
            )
        }
        .map_err(|(_, error)| vk_error("compute-pipeline creation", error))?;
        self.pipeline = pipelines
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("pipeline creation returned no pipeline".into()))?;
        self.create_descriptor_set()
    }

    fn create_descriptor_set(&mut self) -> Result<vk::DescriptorSet, Error> {
        let sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::STORAGE_BUFFER)
            .descriptor_count(1)];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);
        // SAFETY: pool_info points to a live size array.
        self.descriptor_pool =
            unsafe { self.context.device.create_descriptor_pool(&pool_info, None) }
                .map_err(|error| vk_error("descriptor-pool creation", error))?;
        let layouts = [self.descriptor_layout];
        let allocation = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.descriptor_pool)
            .set_layouts(&layouts);
        // SAFETY: pool and layout are live and owned by this device.
        let sets = unsafe { self.context.device.allocate_descriptor_sets(&allocation) }
            .map_err(|error| vk_error("descriptor-set allocation", error))?;
        let set = sets
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("descriptor allocation returned no set".into()))?;
        let buffers = [vk::DescriptorBufferInfo::default()
            .buffer(self.buffer)
            .offset(0)
            .range(OUTPUT_BYTES)];
        let writes = [vk::WriteDescriptorSet::default()
            .dst_set(set)
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&buffers)];
        // SAFETY: descriptor set and buffer are live; write arrays remain valid through the call.
        unsafe { self.context.device.update_descriptor_sets(&writes, &[]) };
        Ok(set)
    }
}
