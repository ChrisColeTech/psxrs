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
    /// The pushed set's writes, pushed as the draw is recorded (`push_sets.rs`).
    pub pushed: Option<super::descriptor_writes::Writes>,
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
    /// Parts copied by an earlier draw of the batch, which this one samples (`shared_parts.rs`).
    pub shared_parts: Vec<Arc<Image>>,
    pub vertex_buffers: Vec<Place>,
    /// The device's copies of kept streams it binds, shared with the ones kept between draws.
    pub kept_streams: Vec<Arc<Piece>>,
    /// The guest memory imports its buffers are bound from (`guest_import.rs`).
    pub guest_chunks: Vec<Arc<super::held::GuestChunk>>,
    /// The guest ranges its program stores to (`GuestRange::stored`), told at its batch's end.
    pub stored: Vec<(u64, u64)>,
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
        // Built ahead on a worker when the command thread asked for it (`pipeline_bank.rs`);
        // a wait for one being built is counted here.
        let pipeline = timed(Phase::Pipelines, || {
            let mut key = PipelineKey::new(request);
            key.feedback = super::pipeline_key::feedback(request, targets);
            held.pipelines.take(key)
        })?;
        let rectangles = super::rectangles::Count::create(context, request)?.map(Arc::new);
        let stages = [Some(&request.vertex), request.pixel.as_ref()];
        // The pushed set, the last stage's, is not allocated (`push_sets.rs`).
        let allocated = pipeline.pushed.unwrap_or(pipeline.stage_sets);
        let mut needed = Capacity::new(allocated)?;
        let bound = stages.iter().flatten().take(allocated);
        // A kept table has a set of its own (`tables.rs`).
        for (_, bound) in bound
            .flat_map(|it| &it.bound)
            .filter(|(_, it)| !matches!(it, Bound::Table(_)))
        {
            needed.add(kind(bound), 1)?;
        }
        let Allocation { sets, lease } = held
            .descriptors
            .allocate(&pipeline.set_layouts[..allocated], needed)?;
        let mut objects = Self {
            context: Arc::clone(context),
            _descriptors: lease,
            sets,
            pushed: None,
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
            shared_parts: Vec::new(),
            vertex_buffers: Vec::new(),
            kept_streams: Vec::new(),
            guest_chunks: Vec::new(),
            stored: Vec::new(),
            index_buffer: None,
            rectangles,
            samples: None,
            counted: None,
            tables: Vec::new(),
            table_targets: Vec::new(),
        };
        for (index, stage) in stages.into_iter().flatten().enumerate() {
            // The pushed set's writes are kept for the push (no set: null).
            let set = objects.sets.get(index).copied().unwrap_or_default();
            objects.stage_set(stage, set, targets, held, stored)?;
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
pub(super) use super::objects_release::release;

impl DrawObjects {
    /// The draw's kept tables, held until its batch has finished: their sets are bound after
    /// the stages', in the pipeline's order (`key_parts::tables`).
    pub fn add_tables(&mut self, tables: Vec<Arc<DeviceTable>>, targets: Vec<u64>) {
        self.sets.extend(tables.iter().map(|table| table.set));
        self.tables = tables;
        self.table_targets = targets;
    }

    pub(super) fn destroy_views(&mut self) {
        self.views.clear();
    }

    pub(super) fn destroy_samplers(&mut self) {
        self.samplers.clear();
    }
}

impl Drop for DrawObjects {
    fn drop(&mut self) {
        self.destroy_views();
        self.destroy_samplers();
    }
}
