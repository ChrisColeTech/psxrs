//! Everything one draw owns or shares on the device besides its targets, released with its batch.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::batch::Load;
use super::descriptor_arena::{Allocation, Lease};
use super::descriptor_capacity::Capacity;
use super::draw_memory::{Place, lengths};
use super::key_parts::kind;
use super::layouts::Pipeline;
use super::parts::PartImages;
use super::pipeline_key::PipelineKey;
use super::sampler_cache::Sampler;
use super::tables::table_set::DeviceTable;
use super::{Held, Target};
use crate::model::Error;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Image, ImageView, Piece};
use crate::services::renderer::request::{Bound, DrawRequest, StoredKey, StreamBytes};

pub(super) struct DrawObjects {
    pub(super) context: Arc<Context>,
    /// Prevents arena reset while any recorded draw still owns these immutable sets.
    _descriptors: Lease,
    pub sets: Vec<vk::DescriptorSet>,
    /// Shared with the ones kept between draws.
    pub pipeline: Arc<Pipeline>,
    pub samplers: Vec<Arc<Sampler>>,
    pub views: Vec<Arc<ImageView>>,
    /// The colour targets' then the depth target's views of their drawn level, when they hold
    /// more than one (`attachments.rs`); kept in `views`.
    pub attachments: Vec<Option<vk::ImageView>>,
    /// The textures the draw samples, shared with the ones kept between draws.
    pub textures: Vec<Arc<Image>>,
    /// Render targets this draw samples, by address; a read-only depth is sampled attached.
    pub sampled_targets: Vec<u64>,
    pub(super) read_depth: Option<u64>,
    /// The parts of render targets that smaller textures show.
    pub parts: Vec<super::parts::Part>,
    /// The targets this draw samples while it writes them (`parts.rs` copies them first).
    pub feedback: Vec<u64>,
    /// The render targets the draw's pixel program stores texels to (`Bound::StorageImage`):
    /// `record.rs` moves each to `GENERAL` before the draw.
    pub storage_targets: Vec<u64>,
    /// The Global Data Share the draw appends to, zeroed before it (`record.rs`).
    pub gds: Option<vk::Buffer>,
    /// Parts copied by an earlier draw of the batch, which this one samples (`shared_parts.rs`).
    pub shared_parts: Vec<Arc<Image>>,
    pub vertex_buffers: Vec<Place>,
    /// The device's copies of kept streams it binds, shared with the ones kept between draws.
    pub kept_streams: Vec<Arc<Piece>>,
    pub index_buffer: Option<Place>,
    /// What a rectangle list's rectangles are counted with.
    pub rectangles: Option<Arc<super::rectangles::Count>>,
    /// What the draw's samples are counted with, when they are.
    pub samples: Option<super::samples::Samples>,
    /// The token its count is kept under once its batch has finished, when it is counted.
    pub counted: Option<u64>,
    /// The kept tables' sets (`tables.rs`) and the targets they show in the feedback-loop layout.
    tables: Vec<Arc<DeviceTable>>,
    pub table_targets: Vec<u64>,
}

impl DrawObjects {
    /// The draw's objects and what its batch must hold. Its data goes into the held memory,
    /// which holds it until the batch has finished.
    pub fn build(
        context: &Arc<Context>,
        request: &DrawRequest,
        targets: &HashMap<u64, Target>,
        held: &mut Held,
        stored: &[(StoredKey, &Image)],
    ) -> Result<(Self, Load), Error> {
        let data = held.memory.begin(lengths(request))?;
        let pipeline = timed(Phase::Pipelines, || {
            let make = |key: &PipelineKey| {
                crate::services::phases::pipeline_created();
                Pipeline::create(context, key)
            };
            let mut key = PipelineKey::new(request);
            key.feedback = super::pipeline_key::feedback(request, targets);
            held.pipelines.get_or(key, make)
        })?;
        let rectangles = super::rectangles::Count::create(context, request)?.map(Arc::new);
        let stages = [Some(&request.vertex), request.pixel.as_ref()];
        let mut needed = Capacity::new(stages.iter().flatten().count())?;
        let bound = stages.iter().flatten().flat_map(|stage| &stage.bound);
        // A kept table has a set of its own (`tables.rs`).
        for (_, bound) in bound.filter(|(_, it)| !matches!(it, Bound::Table(_))) {
            needed.add(kind(bound), 1)?;
        }
        let Allocation { sets, lease } = held
            .descriptors
            .allocate(&pipeline.set_layouts[..pipeline.stage_sets], needed)?;
        let mut objects = Self {
            context: Arc::clone(context),
            _descriptors: lease,
            sets,
            pipeline,
            samplers: Vec::new(),
            views: Vec::new(),
            attachments: Vec::new(),
            textures: Vec::new(),
            sampled_targets: Vec::new(),
            read_depth: request.read_only_depth(),
            parts: Vec::new(),
            feedback: request.feedback.clone(),
            storage_targets: Vec::new(),
            gds: None,
            shared_parts: Vec::new(),
            vertex_buffers: Vec::new(),
            kept_streams: Vec::new(),
            index_buffer: None,
            rectangles,
            samples: None,
            counted: None,
            tables: Vec::new(),
            table_targets: Vec::new(),
        };
        for (index, stage) in stages.into_iter().flatten().enumerate() {
            objects.stage_set(stage, objects.sets[index], targets, held, stored)?;
        }
        let views = &mut objects.views;
        objects.attachments = super::attachments::level_views(request, targets, views)?;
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
/// line says which costs what. What is left (leases, places, pipelines) is `releases`. Views go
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
        // Before the parts: their first holders give them back to the pool.
        draw.shared_parts.clear();
        drop((draw.rectangles.take(), draw.samples.take()));
    });
    let parts = draws.iter_mut().flat_map(|draw| draw.parts.drain(..));
    timed(Phase::ReleaseParts, || {
        parts.for_each(|part| images.give(part))
    });
    timed(Phase::Releases, || drop(draws));
}

impl DrawObjects {
    /// The draw's kept tables, held until its batch has finished: their sets are bound after
    /// the stages', in the pipeline's order (`key_parts::tables`).
    pub fn add_tables(&mut self, tables: Vec<Arc<DeviceTable>>, targets: Vec<u64>) {
        self.sets.extend(tables.iter().map(|table| table.set));
        self.tables = tables;
        self.table_targets = targets;
    }

    fn destroy_views(&mut self) {
        self.views.clear();
    }

    fn destroy_samplers(&mut self) {
        self.samplers.clear();
    }
}

impl Drop for DrawObjects {
    fn drop(&mut self) {
        self.destroy_views();
        self.destroy_samplers();
    }
}
