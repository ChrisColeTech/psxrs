//! Everything one draw owns on the device besides its targets; released when the draw is over.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::Target;
use super::draw_memory::{DrawMemory, Place, lengths};
use super::textures::Textures;
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::resources::Image;
use crate::services::renderer::request::DrawRequest;

pub(super) struct DrawObjects {
    pub(super) context: Arc<Context>,
    pub set_layouts: Vec<vk::DescriptorSetLayout>,
    pub pool: vk::DescriptorPool,
    pub sets: Vec<vk::DescriptorSet>,
    pub layout: vk::PipelineLayout,
    pub modules: Vec<vk::ShaderModule>,
    pub pipeline: vk::Pipeline,
    pub samplers: Vec<vk::Sampler>,
    pub views: Vec<vk::ImageView>,
    /// The textures the draw samples, shared with the ones kept between draws.
    pub textures: Vec<Arc<Image>>,
    /// Render targets this draw samples, by guest address.
    pub sampled_targets: Vec<u64>,
    /// The parts of render targets that smaller textures show.
    pub parts: Vec<super::parts::Part>,
    pub vertex_buffers: Vec<Place>,
    pub index_buffer: Option<Place>,
    /// What a rectangle list's rectangles are counted with.
    pub rectangles: Option<super::rectangles::Count>,
    /// What the draw's samples are counted with, when they are.
    pub samples: Option<super::samples::Samples>,
}

/// How many descriptors of each kind one draw may bind.
const POOL_DESCRIPTORS: u32 = 64;

impl DrawObjects {
    /// The draw's data goes into `memory`, which holds it until the next draw.
    pub fn build(
        context: &Arc<Context>,
        request: &DrawRequest,
        targets: &HashMap<u64, Target>,
        textures: &mut Textures,
        memory: &mut DrawMemory,
    ) -> Result<Self, Error> {
        memory.begin(lengths(request))?;
        let rectangles = super::rectangles::Count::create(context, request)?;
        let device = &context.device;
        let kinds = [
            vk::DescriptorType::STORAGE_BUFFER,
            vk::DescriptorType::UNIFORM_BUFFER,
            vk::DescriptorType::SAMPLED_IMAGE,
            vk::DescriptorType::SAMPLER,
        ];
        let sizes = kinds.map(|kind| {
            vk::DescriptorPoolSize::default()
                .ty(kind)
                .descriptor_count(POOL_DESCRIPTORS)
        });
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .max_sets(2)
            .pool_sizes(&sizes);
        // SAFETY: pool_info points at the live sizes array; the pool is released in Drop.
        let pool = unsafe { device.create_descriptor_pool(&pool_info, None) }
            .map_err(|error| vk_error("descriptor-pool creation", error))?;
        let mut objects = Self {
            context: Arc::clone(context),
            set_layouts: Vec::new(),
            pool,
            sets: Vec::new(),
            layout: vk::PipelineLayout::null(),
            modules: Vec::new(),
            pipeline: vk::Pipeline::null(),
            samplers: Vec::new(),
            views: Vec::new(),
            textures: Vec::new(),
            sampled_targets: Vec::new(),
            parts: Vec::new(),
            vertex_buffers: Vec::new(),
            index_buffer: None,
            rectangles,
            samples: None,
        };
        let (vertex, pixel) = (vk::ShaderStageFlags::VERTEX, vk::ShaderStageFlags::FRAGMENT);
        objects.stage_set(&request.vertex, vertex, targets, textures, memory)?;
        if let Some(stage) = &request.pixel {
            objects.stage_set(stage, pixel, targets, textures, memory)?;
        }
        let layout_info = vk::PipelineLayoutCreateInfo::default().set_layouts(&objects.set_layouts);
        // SAFETY: the set layouts are live and belong to this device.
        objects.layout = unsafe { device.create_pipeline_layout(&layout_info, None) }
            .map_err(|error| vk_error("pipeline-layout creation", error))?;
        timed(Phase::Pipelines, || objects.create_pipeline(request))?;
        for stream in &request.streams {
            objects.vertex_buffers.push(memory.put(&stream.bytes)?);
        }
        if let Some((bytes, _)) = &request.indices {
            objects.index_buffer = Some(memory.put(bytes)?);
        }
        Ok(objects)
    }
}

impl Drop for DrawObjects {
    fn drop(&mut self) {
        let device = &self.context.device;
        // SAFETY: the handles are owned here or null, and the draw's submission was waited
        // for before this runs; destroying the pool frees its sets.
        unsafe {
            device.destroy_pipeline(self.pipeline, None);
            for module in &self.modules {
                device.destroy_shader_module(*module, None);
            }
            device.destroy_pipeline_layout(self.layout, None);
            device.destroy_descriptor_pool(self.pool, None);
            for layout in &self.set_layouts {
                device.destroy_descriptor_set_layout(*layout, None);
            }
            for view in &self.views {
                device.destroy_image_view(*view, None);
            }
            for sampler in &self.samplers {
                device.destroy_sampler(*sampler, None);
            }
        }
    }
}
