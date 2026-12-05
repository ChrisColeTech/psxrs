//! The device side of a draw: recorded with others and submitted with them (`record`), or
//! alone (`draw`). Targets, textures, pipelines, the buffers that draws put their data in and
//! the device's copies of kept vertex streams are kept between batches. A draw's descriptor
//! sets come from a completion-owned arena; draws lease cached immutable views and samplers.

mod batch;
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
mod objects;
mod parts;
mod pipeline;
mod pipeline_key;
mod query_completion;
mod record;
mod rectangles;
mod retirement;
mod sampler_cache;
mod sampler_key;
mod samples;
mod sets;
mod shared_parts;
mod slots;
mod stored;
mod stream_buffers;
mod targets;
mod texture_limits;
mod textures;
mod zeros;
use super::{context::Context, resources::Commands};
use crate::model::Error;
use crate::services::flushes::Flush;
use crate::services::phases::{Phase, timed};
use crate::services::renderer::request::DrawRequest;
use batch::Batch;
use held::Held;
pub(crate) use kept_texture::{KeptIndex, KeptTexture};
use objects::DrawObjects;
use retirement::{Retained, Retention};
use samples::Samples;
use std::collections::HashMap;
use std::sync::Arc;
pub(crate) use stored::{DispatchImage, DispatchRun};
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
            retention,
            #[cfg(test)]
            dirty: None,
            context: Arc::clone(context),
        })
    }

    /// The kept textures, to look at without the device: a look changes nothing, isn't a use,
    /// and never ends a batch.
    pub fn texture_index(&self) -> KeptIndex {
        self.held.textures.index()
    }

    /// Whether a read past a bound buffer reads 0 (`Supported::robust_buffers`).
    pub fn robust_buffers(&self) -> bool {
        self.context.supported.robust_buffers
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
    /// latest. A draw that is refused leaves the ones before it as they were.
    pub fn record(&mut self, request: &DrawRequest) -> Result<(), Error> {
        self.add(request, None)?;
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

    /// `counted`: the token a counted draw's count is kept under.
    fn add(&mut self, request: &DrawRequest, counted: Option<u64>) -> Result<(), Error> {
        self.commands.check()?;
        self.retention.check()?;
        self.held.descriptors.check()?;
        if let Some(color) = request.color {
            self.ensure_from(color, request.color_start)?;
        }
        if let Some(depth) = &request.depth {
            self.ensure(depth.target, true)?;
        }
        if !self.batch.is_open() {
            self.held.parts.shared.clear();
        }
        let (mut objects, load) =
            DrawObjects::build(&self.context, request, &self.targets, &mut self.held)?;
        if counted.is_some() {
            objects.samples = Samples::create(&self.context)?;
        }
        objects.counted = counted;
        record::check(request, &objects, &self.targets)?;
        timed(Phase::Draws, || {
            let buffer = self.batch.record(&mut self.commands)?;
            let (device, targets) = (&self.context.device, &mut self.targets);
            let recorded = record::draw(device, buffer, request, &objects, targets);
            if recorded.is_ok() {
                self.held.parts.shared.add(&objects.parts);
            }
            // Even after an error, the commands that were recorded use them.
            self.batch.hold(objects, load);
            recorded
        })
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
