//! What draws share besides the targets, kept from batch to batch.

use std::collections::HashMap;
use std::sync::Arc;

use super::descriptor_arena::DescriptorArena;
use super::draw_memory::DrawMemory;
use super::parts::PartImages;
use super::pipeline_bank::PipelineBank;
use super::sampler_cache::Samplers;
use super::stored::Stored;
use super::stored::stored_surfaces::Sampled;
use super::stream_buffers::StreamBuffers;
use super::tables::DeviceTables;
use super::textures::Textures;
use crate::constants::cache::KEPT_PIPELINES as KEPT;
use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::worker_pool::WorkerPool;

#[path = "guest_import.rs"]
mod guest_import;
pub(super) use guest_import::GuestImports;
// The wave model's pieces share these imports; the draw tests' copy of this module has none.
#[allow(unused_imports)]
pub(in crate::services::platform) use guest_import::{GuestChunk, forget_shared, prefetch, shared};

use crate::services::renderer::request::GuestRange;
use crate::services::renderer::stencil_planes::StencilPlanes;

#[path = "unwaited.rs"]
pub(super) mod unwaited;

pub(super) struct Held {
    /// New targets' fills, sent and not waited for.
    pub(super) unwaited: unwaited::Unwaited,
    /// Targets another replaced, held until the device has finished what may use them.
    pub(super) replaced: Vec<super::targets::Target>,
    /// Images a copy sent and not waited for still reads (`stored.rs`), each until it is done.
    pub(super) late: Vec<(
        crate::services::completion::Done,
        Vec<crate::services::platform::resources::Image>,
    )>,
    pub(super) samplers: Samplers,
    pub(super) descriptor_updates: u64,
    /// All sets allocated for this recording slot, retired with its command buffer.
    pub(super) descriptors: DescriptorArena,
    pub(super) textures: Textures,
    pub(super) memory: DrawMemory,
    pub(super) streams: StreamBuffers,
    /// Shared with the command thread, which asks for a draw's pipeline ahead of it.
    pub(super) pipelines: Arc<PipelineBank>,
    /// The pipeline the draw being recorded had resolved as it was queued
    /// (`RenderDevice::record_resolved`), taken by its objects.
    pub(super) resolved: Option<super::Resolved>,
    /// Images for parts of targets whose batches have finished.
    pub(super) parts: PartImages,
    /// The images dispatches stored to, by guest address (`stored.rs`).
    pub(super) stored: HashMap<u64, Stored>,
    /// The images dispatches sampled, by guest address, with the texels uploaded to them
    /// (`stored_surfaces.rs`, `renderer/wave_texels.rs`).
    pub(super) sampled: HashMap<u64, Sampled>,
    /// The kept bindless tables (`tables.rs`).
    pub(super) tables: DeviceTables,
    /// The guest memory a storage buffer is bound from, imported once per grid cell and
    /// generation (`guest_import.rs`); `None` until a draw needs one.
    pub(super) imports: Option<GuestImports>,
    /// The drawn depth targets' stencil planes (`stencil_views.rs`).
    pub(super) planes: StencilPlanes,
}

impl Held {
    /// The buffer a guest binding reads: the range imported once, `offset` bytes into `base`.
    /// The draw keeps the import (`GuestChunk`) until its batch has finished.
    pub(super) fn guest_buffer(
        &mut self,
        context: &Arc<Context>,
        range: &GuestRange,
    ) -> Result<(ash::vk::DescriptorBufferInfo, Arc<GuestChunk>), Error> {
        let imports = match &mut self.imports {
            Some(imports) => imports,
            empty => empty.insert(GuestImports::create(context)?),
        };
        let (chunk, at) = imports.chunk(range)?;
        let info = ash::vk::DescriptorBufferInfo::default()
            .buffer(chunk.buffer)
            .offset(at + range.offset)
            .range(range.bytes);
        Ok((info, chunk))
    }

    pub(super) fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            unwaited: unwaited::Unwaited::new(context),
            replaced: Vec::new(),
            late: Vec::new(),
            samplers: Samplers::new(context),
            descriptor_updates: 0,
            descriptors: DescriptorArena::new(context),
            textures: Textures::create(context)?,
            memory: DrawMemory::create(context),
            streams: StreamBuffers::create(context)?,
            // No workers, no store: each pipeline is built at its draw (`with_pipelines`).
            pipelines: PipelineBank::new(context, Arc::new(WorkerPool::new(0, "")), None, KEPT),
            resolved: None,
            parts: PartImages::default(),
            stored: HashMap::new(),
            sampled: HashMap::new(),
            tables: DeviceTables::default(),
            imports: None,
            planes: StencilPlanes::default(),
        })
    }
}

impl super::RenderDevice {
    /// The device's draws take their pipelines from `bank` (`pipeline_bank.rs`).
    pub fn with_pipelines(mut self, bank: Arc<PipelineBank>) -> Self {
        self.held.pipelines = bank;
        self
    }

    /// Where the command thread asks for a queued draw's pipeline.
    pub fn pipelines(&self) -> Arc<PipelineBank> {
        Arc::clone(&self.held.pipelines)
    }
}
