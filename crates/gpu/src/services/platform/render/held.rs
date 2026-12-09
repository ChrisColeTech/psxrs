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
use super::stored::stored_surfaces::Sampled;
use super::stream_buffers::StreamBuffers;
use super::tables::DeviceTables;
use super::textures::Textures;
use crate::constants::KEPT_PIPELINES;
use crate::model::Error;
use crate::services::kept::Kept;
use crate::services::platform::context::Context;

#[path = "guest_import.rs"]
mod guest_import;
pub(super) use guest_import::GuestImports;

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
    /// The images dispatches sampled, by guest address, with the texels uploaded to them
    /// (`stored_surfaces.rs`, `renderer/wave_texels.rs`).
    pub(super) sampled: HashMap<u64, Sampled>,
    /// The kept bindless tables (`tables.rs`).
    pub(super) tables: DeviceTables,
    /// The guest memory a large storage buffer is bound from, imported once per range
    /// (`guest_import.rs`); `None` until a draw needs one.
    pub(super) imports: Option<GuestImports>,
}

impl Held {
    /// The buffer a guest binding reads: the range imported once, `offset` bytes into `base`.
    pub(super) fn guest_buffer(
        &mut self,
        context: &Arc<Context>,
        (base, offset, bytes): (usize, u64, u64),
    ) -> Result<ash::vk::DescriptorBufferInfo, Error> {
        let imports = match &mut self.imports {
            Some(imports) => imports,
            empty => empty.insert(GuestImports::create(context)?),
        };
        let buffer = imports.buffer(base, offset + bytes)?;
        Ok(ash::vk::DescriptorBufferInfo::default()
            .buffer(buffer)
            .offset(offset)
            .range(bytes))
    }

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
            sampled: HashMap::new(),
            tables: DeviceTables::default(),
            imports: None,
        })
    }
}
