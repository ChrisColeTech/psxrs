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

/// `OpCapability`, as its first word has it (one operand), and `GroupNonUniform`, which every
/// module that reads another invocation declares (SPIR-V 1.6, 3.31 and 2.4).
const CAPABILITY_WORD: u32 = 2 << 16 | 17;
const GROUP_NON_UNIFORM: u32 = 61;
/// The module's header words, before its first instruction.
const HEADER: usize = 5;

/// Whether the module reads other invocations of its subgroup: an instruction at a time,
/// each as long as its first word's high half says.
fn reads_other_lanes(spirv: &[u32]) -> bool {
    let mut at = HEADER;
    while let Some(&first) = spirv.get(at) {
        if first == CAPABILITY_WORD && spirv.get(at + 1) == Some(&GROUP_NON_UNIFORM) {
            return true;
        }
        match (first >> 16) as usize {
            0 => return false,
            words => at += words,
        }
    }
    false
}

impl Objects {
    /// Each binding with its descriptor type and count (more than one for a bindless table's
    /// array). Refused by name when the module reads other lanes of a wave and the device's
    /// subgroups aren't 32 invocations (`Supported::subgroups_of_32`).
    pub fn create(
        context: &Arc<Context>,
        spirv: &[u32],
        bindings: &[(u32, vk::DescriptorType, u32)],
    ) -> Result<Self, Error> {
        if reads_other_lanes(spirv) && !context.supported.subgroups_of_32 {
            return Err(Error::Driver(
                "the module reads other lanes of a wave of 32, and the device's subgroups \
                 aren't 32 invocations with ballots and shuffles"
                    .into(),
            ));
        }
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
        bindings: &[(u32, vk::DescriptorType, u32)],
    ) -> Result<(), Error> {
        let device = &self.context.device;
        let bindings: Vec<_> = bindings
            .iter()
            .map(|(binding, kind, count)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(*binding)
                    .descriptor_type(*kind)
                    .descriptor_count(*count)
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

    fn create_set(&mut self, bindings: &[(u32, vk::DescriptorType, u32)]) -> Result<(), Error> {
        let device = &self.context.device;
        let sizes: Vec<_> = bindings
            .iter()
            .map(|(_, kind, count)| {
                vk::DescriptorPoolSize::default()
                    .ty(*kind)
                    .descriptor_count(*count)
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

#[cfg(test)]
#[path = "tests/compute_objects.rs"]
mod tests;
