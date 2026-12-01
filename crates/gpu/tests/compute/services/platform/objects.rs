//! A compute pipeline and its one descriptor set, which release themselves.

use std::sync::Arc;

use ash::vk;

use super::context::{Context, vk_error};
use crate::constants::ENTRY_POINT;
use crate::model::Error;

pub(super) struct Objects {
    context: Arc<Context>,
    pub set_layout: vk::DescriptorSetLayout,
    pub layout: vk::PipelineLayout,
    shader: vk::ShaderModule,
    pub pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    pub set: vk::DescriptorSet,
}

impl Objects {
    pub fn create(
        context: &Arc<Context>,
        spirv: &[u32],
        bindings: &[(u32, vk::DescriptorType)],
    ) -> Result<Self, Error> {
        let mut objects = Self {
            context: Arc::clone(context),
            set_layout: vk::DescriptorSetLayout::null(),
            layout: vk::PipelineLayout::null(),
            shader: vk::ShaderModule::null(),
            pipeline: vk::Pipeline::null(),
            pool: vk::DescriptorPool::null(),
            set: vk::DescriptorSet::null(),
        };
        objects.create_pipeline(spirv, bindings)?;
        objects.create_set(bindings)?;
        Ok(objects)
    }

    fn create_pipeline(
        &mut self,
        spirv: &[u32],
        bindings: &[(u32, vk::DescriptorType)],
    ) -> Result<(), Error> {
        let device = &self.context.device;
        let bindings: Vec<_> = bindings
            .iter()
            .map(|(binding, kind)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(*binding)
                    .descriptor_type(*kind)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::COMPUTE)
            })
            .collect();
        let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        // SAFETY: the bindings outlive the call; the layout is released in Drop.
        self.set_layout = unsafe { device.create_descriptor_set_layout(&info, None) }
            .map_err(|error| vk_error("descriptor-set layout creation", error))?;
        let layouts = [self.set_layout];
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        // SAFETY: the set layout is live; the pipeline layout is released in Drop.
        self.layout = unsafe { device.create_pipeline_layout(&info, None) }
            .map_err(|error| vk_error("pipeline-layout creation", error))?;
        let info = vk::ShaderModuleCreateInfo::default().code(spirv);
        // SAFETY: the words are aligned and outlive the call; released in Drop.
        self.shader = unsafe { device.create_shader_module(&info, None) }
            .map_err(|error| vk_error("shader-module creation", error))?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(self.shader)
            .name(ENTRY_POINT);
        let info = [vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(self.layout)];
        let cache = vk::PipelineCache::null();
        // SAFETY: the module and the layout are live; the pipeline is released in Drop.
        let pipelines = unsafe { device.create_compute_pipelines(cache, &info, None) }
            .map_err(|(_, error)| vk_error("compute-pipeline creation", error))?;
        self.pipeline = pipelines
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("no pipeline was created".into()))?;
        Ok(())
    }

    fn create_set(&mut self, bindings: &[(u32, vk::DescriptorType)]) -> Result<(), Error> {
        let device = &self.context.device;
        let sizes: Vec<_> = bindings
            .iter()
            .map(|(_, kind)| {
                vk::DescriptorPoolSize::default()
                    .ty(*kind)
                    .descriptor_count(1)
            })
            .collect();
        let info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);
        // SAFETY: the sizes outlive the call; the pool is released in Drop.
        self.pool = unsafe { device.create_descriptor_pool(&info, None) }
            .map_err(|error| vk_error("descriptor-pool creation", error))?;
        let layouts = [self.set_layout];
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(self.pool)
            .set_layouts(&layouts);
        // SAFETY: the pool and the layout are live, and the pool has room for this one set.
        let sets = unsafe { device.allocate_descriptor_sets(&info) }
            .map_err(|error| vk_error("descriptor-set allocation", error))?;
        self.set = sets
            .first()
            .copied()
            .ok_or_else(|| Error::Driver("no descriptor set was allocated".into()))?;
        Ok(())
    }
}

impl Drop for Objects {
    fn drop(&mut self) {
        let device = &self.context.device;
        // SAFETY: the handles are owned here, and destroying a null one does nothing. Every
        // dispatch waited for its fence.
        unsafe {
            device.destroy_descriptor_pool(self.pool, None);
            device.destroy_pipeline(self.pipeline, None);
            device.destroy_shader_module(self.shader, None);
            device.destroy_pipeline_layout(self.layout, None);
            device.destroy_descriptor_set_layout(self.set_layout, None);
        }
    }
}
