//! What draws share besides the targets, kept from batch to batch.

use std::collections::HashMap;
use std::sync::Arc;

use super::descriptor_arena::DescriptorArena;
use super::draw_memory::DrawMemory;
use super::layouts::Pipeline;
use super::parts::PartImages;
use super::pipeline_key::PipelineKey;
use super::sampler_cache::Samplers;
use super::stored::Stored;
use super::stream_buffers::StreamBuffers;
use super::tables::DeviceTables;
use super::textures::Textures;
use crate::constants::KEPT_PIPELINES;
use crate::model::Error;
use crate::services::kept::Kept;
use crate::services::platform::context::Context;

pub(super) struct Held {
    pub(super) samplers: Samplers,
    pub(super) descriptor_updates: u64,
    /// All sets allocated for this recording slot, retired with its command buffer.
    pub(super) descriptors: DescriptorArena,
    pub(super) textures: Textures,
    pub(super) memory: DrawMemory,
    pub(super) streams: StreamBuffers,
    pub(super) pipelines: Kept<PipelineKey, Pipeline>,
    /// Images for parts of targets whose batches have finished.
    pub(super) parts: PartImages,
    /// The images dispatches stored to, by guest address (`stored.rs`).
    pub(super) stored: HashMap<u64, Stored>,
    /// The kept bindless tables (`tables.rs`).
    pub(super) tables: DeviceTables,
}

impl Held {
    pub(super) fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            samplers: Samplers::new(context),
            descriptor_updates: 0,
            descriptors: DescriptorArena::new(context),
            textures: Textures::create(context)?,
            memory: DrawMemory::create(context),
            streams: StreamBuffers::create(context)?,
            pipelines: Kept::new(KEPT_PIPELINES),
            parts: PartImages::default(),
            stored: HashMap::new(),
            tables: DeviceTables::default(),
        })
    }
}
