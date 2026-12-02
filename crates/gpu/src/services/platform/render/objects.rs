//! Everything one draw owns or shares on the device besides its targets; released when its
//! batch has finished.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::batch::Load;
use super::draw_memory::{Place, lengths};
use super::layouts::Pipeline;
use super::parts::PartImages;
use super::pipeline_key::PipelineKey;
use super::{Held, Target};
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::resources::{Image, Piece};
use crate::services::renderer::request::{DrawRequest, StreamBytes};

pub(super) struct DrawObjects {
    pub(super) context: Arc<Context>,
    pub pool: vk::DescriptorPool,
    pub sets: Vec<vk::DescriptorSet>,
    /// Shared with the ones kept between draws.
    pub pipeline: Arc<Pipeline>,
    pub samplers: Vec<vk::Sampler>,
    pub views: Vec<vk::ImageView>,
    /// The textures the draw samples, shared with the ones kept between draws.
    pub textures: Vec<Arc<Image>>,
    /// Render targets this draw samples, by guest address.
    pub sampled_targets: Vec<u64>,
    /// The parts of render targets that smaller textures show.
    pub parts: Vec<super::parts::Part>,
    pub vertex_buffers: Vec<Place>,
    /// The device's copies of kept streams it binds, shared with the ones kept between draws.
    pub kept_streams: Vec<Arc<Piece>>,
    pub index_buffer: Option<Place>,
    /// What a rectangle list's rectangles are counted with.
    pub rectangles: Option<super::rectangles::Count>,
    /// What the draw's samples are counted with, when they are.
    pub samples: Option<super::samples::Samples>,
}

/// How many descriptors of each kind one draw may bind.
const POOL_DESCRIPTORS: u32 = 64;

impl DrawObjects {
    /// The draw's objects and what its batch must hold. Its data goes into the held memory,
    /// which holds it until the batch has finished.
    pub fn build(
        context: &Arc<Context>,
        request: &DrawRequest,
        targets: &HashMap<u64, Target>,
        held: &mut Held,
    ) -> Result<(Self, Load), Error> {
        let data = held.memory.begin(lengths(request))?;
        let pipeline = timed(Phase::Pipelines, || {
            let make = |key: &PipelineKey| Pipeline::create(context, key);
            held.pipelines.get_or(PipelineKey::new(request), make)
        })?;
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
            pool,
            sets: Vec::new(),
            pipeline,
            samplers: Vec::new(),
            views: Vec::new(),
            textures: Vec::new(),
            sampled_targets: Vec::new(),
            parts: Vec::new(),
            vertex_buffers: Vec::new(),
            kept_streams: Vec::new(),
            index_buffer: None,
            rectangles,
            samples: None,
        };
        let layouts = objects.pipeline.set_layouts.clone();
        let stages = [Some(&request.vertex), request.pixel.as_ref()];
        for (stage, layout) in stages.into_iter().flatten().zip(layouts) {
            objects.stage_set(stage, layout, targets, held)?;
        }
        for stream in &request.streams {
            let place = match &stream.bytes {
                StreamBytes::Read(bytes) => held.memory.put(bytes)?,
                StreamBytes::Kept(bytes) => {
                    let piece = timed(Phase::Buffers, || held.streams.bind(bytes))?;
                    let (buffer, offset) = (piece.block.buffer, piece.offset);
                    let size = (bytes.len() as u64).max(1);
                    objects.kept_streams.push(piece);
                    Place {
                        buffer,
                        offset,
                        size,
                    }
                }
            };
            objects.vertex_buffers.push(place);
        }
        if let Some((bytes, _)) = &request.indices {
            objects.index_buffer = Some(held.memory.put(bytes)?);
        }
        let (textures, texture_bytes) = held.textures.take_made();
        let parts: u64 = objects.parts.iter().map(|part| part.image.bytes).sum();
        let load = Load {
            draws: 1,
            samplers: objects.samplers.len(),
            images: objects.parts.len() + textures,
            bytes: data + parts + texture_bytes,
        };
        Ok((objects, load))
    }
}

/// Releases a finished batch's draws, each kind of object in its own phase, so the progress
/// line says which costs what. What is left (pools, places, pipelines) is `releases`. Views go
/// before the images they show, as in `Drop`. The batch has finished: its parts' images are
/// kept for later batches.
pub(super) fn release(mut draws: Vec<DrawObjects>, images: &mut PartImages) {
    let mut each = |phase, take: &dyn Fn(&mut DrawObjects)| {
        timed(phase, || draws.iter_mut().for_each(take));
    };
    each(Phase::ReleaseViews, &|draw| draw.destroy_views());
    each(Phase::ReleaseSamplers, &|draw| draw.destroy_samplers());
    each(Phase::ReleaseTextures, &|draw| draw.textures.clear());
    each(Phase::ReleaseOthers, &|draw| {
        draw.kept_streams.clear();
        drop((draw.rectangles.take(), draw.samples.take()));
    });
    let parts = draws.iter_mut().flat_map(|draw| draw.parts.drain(..));
    timed(Phase::ReleaseParts, || {
        parts.for_each(|part| images.give(part))
    });
    timed(Phase::Releases, || drop(draws));
}

impl DrawObjects {
    fn destroy_views(&mut self) {
        for view in self.views.drain(..) {
            // SAFETY: the view is owned here, and its draw's batch has finished, or nothing
            // recorded with it was or will be submitted.
            unsafe { self.context.device.destroy_image_view(view, None) };
        }
    }

    fn destroy_samplers(&mut self) {
        for sampler in self.samplers.drain(..) {
            // SAFETY: as for the views.
            unsafe { self.context.device.destroy_sampler(sampler, None) };
        }
    }
}

impl Drop for DrawObjects {
    fn drop(&mut self) {
        self.destroy_views();
        self.destroy_samplers();
        // SAFETY: the pool is owned here. The draw's batch has finished, or nothing that was
        // recorded with it was or will be submitted. Destroying the pool frees its sets.
        unsafe { self.context.device.destroy_descriptor_pool(self.pool, None) };
    }
}
