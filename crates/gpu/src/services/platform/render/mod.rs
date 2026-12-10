//! The device side of a draw: recorded with others and submitted with them (`record`), or
//! alone (`draw`). Targets, textures, pipelines, the buffers that draws put their data in and
//! the device's copies of kept vertex streams are kept between batches. A draw's descriptor
//! sets come from a completion-owned arena; draws lease cached immutable views and samplers.

mod add;
mod attach;
mod attachments;
mod batch;
mod blend_states;
mod depth_read;
mod descriptor_arena;
mod descriptor_capacity;
mod descriptor_device;
mod descriptor_writes;
mod draw_memory;
mod ending;
mod flight;
mod held;
mod kept_texture;
mod key_parts;
mod layouts;
mod mesh_draw;
mod objects;
mod objects_release;
#[path = "part_shown.rs"]
mod part_shown;
mod parts;
mod pass;
mod pipeline;
mod pipeline_bank;
mod pipeline_codec;
mod pipeline_key;
mod queries;
mod query_completion;
mod record;
mod record_draw;
mod rectangles;
mod retirement;
mod sampler_cache;
mod sampler_key;
mod samples;
mod sets;
mod shared_parts;
mod slots;
mod stencil_views;
mod storage_images;
mod stored;
mod stored_images;
mod stream_buffers;
mod tables;
mod targets;
mod texture_limits;
mod textures;
mod vertex_input;
mod zeros;
use super::{context::Context, resources::Commands};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::renderer::request::DrawRequest;
use batch::Batch;
use held::Held;
#[allow(unused_imports)]
pub(in crate::services::platform) use held::{GuestChunk, forget_shared, shared};
pub(crate) use kept_texture::{KeptIndex, KeptTexture};
use objects::DrawObjects;
pub(crate) use pipeline_bank::PipelineBank;
use retirement::{Retained, Retention};
use std::collections::HashMap;
use std::sync::Arc;
pub(crate) use stored::{DispatchImage, DispatchRun};
pub(crate) use tables::{TableImage, TableImageIndex};
use targets::Target;

pub(crate) struct RenderDevice {
    retention: Retention,
    flight: Retained<flight::Flight>,
    targets: Retained<HashMap<u64, Target>>,
    held: Retained<Held>,
    batch: Retained<Batch>,
    commands: Retained<Commands>,
    /// For new targets only, whose contents are set before any draw that uses them.
    fills: Retained<Commands>,
    /// Counted draws' counts, kept until taken (`samples.rs`).
    counts: samples::Counts,
    /// The storage images the draw just recorded made, to read back once it has run
    /// (`record_stored`, `docs/waves/M7.md` §20).
    stored_made: Vec<(
        crate::model::descriptors::Texture,
        crate::services::renderer::request::StoredKey,
        crate::services::platform::resources::Image,
    )>,
    /// What a test fills each new target with before its zeros, so no area is zero by chance.
    #[cfg(test)]
    dirty: Option<zeros::Fill>,
    context: Arc<Context>,
}

impl RenderDevice {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        let retention = Retention::default();
        Ok(Self {
            flight: Retained::new(flight::Flight::default(), &retention),
            targets: Retained::new(HashMap::new(), &retention),
            held: Retained::new(Held::create(context)?, &retention),
            batch: Retained::new(Batch::new(), &retention),
            commands: Retained::new(Commands::create(context)?, &retention),
            fills: Retained::new(Commands::create(context)?, &retention),
            counts: samples::Counts::default(),
            stored_made: Vec::new(),
            retention,
            #[cfg(test)]
            dirty: None,
            context: Arc::clone(context),
        })
    }

    /// Executes one draw alone, after everything recorded before it, and waits for the device
    /// to finish it. Only the device's own tests draw this way since W-HTILE.
    #[cfg(test)]
    pub fn draw(&mut self, request: &DrawRequest) -> Result<(), Error> {
        self.alone(request, false).map(drop)
    }

    /// As `draw`, and answers how many samples passed its tests; `None` when the device can't
    /// count them exactly. Titles count in batches since P06 (`record_counting`).
    #[cfg(test)]
    pub fn draw_counting(&mut self, request: &DrawRequest) -> Result<Option<u64>, Error> {
        self.alone(request, true)
    }

    #[cfg(test)]
    fn alone(&mut self, request: &DrawRequest, counting: bool) -> Result<Option<u64>, Error> {
        self.finish(Flush::Alone)?;
        let token = counting.then(|| self.counts.token());
        self.add(request, token)?;
        self.end_batch(Flush::Alone)?;
        Ok(token.and_then(|token| self.count(token)))
    }

    /// Records one draw after the ones before it. It is done when `finish` returns, at the
    /// latest. A draw that is refused leaves the ones before it as they were. A draw that
    /// stores to an image is recorded alone instead (`record_stored`), so its image can be
    /// read back before anything else samples the memory.
    pub fn record(&mut self, request: &DrawRequest) -> Result<(), Error> {
        if request.stored_images().next().is_some() {
            let text = "a draw that stores to an image is recorded by record_stored";
            return Err(Error::Driver(text.into()));
        }
        let traced = crate::services::renderer::draw_trace::print(request);
        self.add(request, None)?;
        if crate::services::renderer::draw_trace::alone() {
            self.finish(Flush::Alone)?;
            if crate::services::renderer::draw_trace::traced() {
                eprintln!("draw trace {traced}: finished");
            }
            return Ok(());
        }
        match self.batch.is_full() || self.held.memory.is_full() {
            true => self.finish(Flush::Full),
            false => Ok(()),
        }
    }

    /// Executes every recorded draw and waits for the device to finish them. It refuses once
    /// a submission has failed, even when nothing is recorded.
    pub fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.commands.check()?;
        self.retention.check()?;
        self.held.descriptors.check()?;
        self.end_batch(why)
    }
}

#[cfg(test)]
#[path = "tests/barriers.rs"]
mod barriers;
#[cfg(test)]
#[path = "tests/batch_timing.rs"]
mod batch_timing;
#[cfg(test)]
#[path = "tests/batches.rs"]
mod batches;
#[cfg(test)]
#[path = "tests/depth_bias.rs"]
mod depth_bias;
#[cfg(test)]
#[path = "tests/depth_ranges.rs"]
mod depth_ranges;
#[cfg(test)]
#[path = "tests/descriptor_batches.rs"]
mod descriptor_batches;
#[cfg(test)]
#[path = "tests/object_caches.rs"]
mod object_caches;
#[cfg(test)]
#[path = "tests/overlap_device.rs"]
mod overlap_device;
#[cfg(test)]
#[path = "tests/requests.rs"]
mod requests;
