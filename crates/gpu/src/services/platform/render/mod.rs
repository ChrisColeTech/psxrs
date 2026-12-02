//! The device side of a draw: recorded with others and submitted with them (`record`), or
//! alone (`draw`). Targets, textures, pipelines, the buffers that draws put their data in and
//! the device's copies of kept vertex streams are kept between batches. A draw's descriptor
//! sets, views and samplers are made for it, and released when its batch has finished.

mod batch;
mod draw_memory;
mod kept_texture;
mod key_parts;
mod layouts;
mod objects;
mod parts;
mod pipeline;
mod pipeline_key;
mod record;
mod rectangles;
mod samples;
mod sets;
mod stream_buffers;
mod targets;
mod texture_limits;
mod textures;
mod zeros;

use std::collections::HashMap;
use std::sync::Arc;

use super::{context::Context, resources::Commands};
use crate::constants::KEPT_PIPELINES;
use crate::model::Error;
use crate::services::flushes::{self, Flush};
use crate::services::phases::{Phase, timed};
use crate::services::renderer::request::{DrawRequest, TextureKey};
use crate::services::{batch_times, kept::Kept};
use batch::Batch;
use draw_memory::DrawMemory;
pub(crate) use kept_texture::KeptTexture;
use layouts::Pipeline;
use objects::DrawObjects;
use pipeline_key::PipelineKey;
use samples::Samples;
use stream_buffers::StreamBuffers;
use targets::Target;
use textures::Textures;

/// What draws share, besides the targets.
struct Held {
    textures: Textures,
    memory: DrawMemory,
    streams: StreamBuffers,
    pipelines: Kept<PipelineKey, Pipeline>,
}

pub(crate) struct RenderDevice {
    targets: HashMap<u64, Target>,
    held: Held,
    batch: Batch,
    commands: Commands,
    /// For new targets only, whose contents are set before any draw that uses them.
    fills: Commands,
    /// What a test fills each new target with before its zeros, so no area is zero by chance.
    #[cfg(test)]
    dirty: Option<zeros::Fill>,
    context: Arc<Context>,
}

impl RenderDevice {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            targets: HashMap::new(),
            held: Held {
                textures: Textures::create(context)?,
                memory: DrawMemory::create(context),
                streams: StreamBuffers::create(context)?,
                pipelines: Kept::new(KEPT_PIPELINES),
            },
            batch: Batch::new(),
            commands: Commands::create(context)?,
            fills: Commands::create(context)?,
            #[cfg(test)]
            dirty: None,
            context: Arc::clone(context),
        })
    }

    /// The kept image of the texture and the bytes it was made from. Only a look: it changes
    /// nothing, isn't a use, and never ends a batch.
    pub fn kept_texture(&self, key: &TextureKey) -> Option<KeptTexture> {
        self.held.textures.kept(key)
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
    /// count them exactly. The count is this draw's only: it is alone in its batch.
    pub fn draw_counting(&mut self, request: &DrawRequest) -> Result<Option<u64>, Error> {
        self.alone(request, true)
    }

    fn alone(&mut self, request: &DrawRequest, counting: bool) -> Result<Option<u64>, Error> {
        self.finish(Flush::Alone)?;
        self.add(request, counting)?;
        self.end_batch(Flush::Alone)
    }

    /// Records one draw after the ones before it. It is done when `finish` returns, at the
    /// latest. A draw that is refused leaves the ones before it as they were.
    pub fn record(&mut self, request: &DrawRequest) -> Result<(), Error> {
        self.add(request, false)?;
        match self.batch.is_full() || self.held.memory.is_full() {
            true => self.finish(Flush::Full),
            false => Ok(()),
        }
    }

    /// Executes every recorded draw and waits for the device to finish them. It refuses once
    /// a submission has failed, even when nothing is recorded.
    pub fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.commands.check()?;
        self.end_batch(why).map(drop)
    }

    fn add(&mut self, request: &DrawRequest, counting: bool) -> Result<(), Error> {
        if let Some(color) = request.color {
            self.ensure(color, false)?;
        }
        if let Some(depth) = &request.depth {
            self.ensure(depth.target, true)?;
        }
        let (mut objects, load) =
            DrawObjects::build(&self.context, request, &self.targets, &mut self.held)?;
        if counting {
            objects.samples = Samples::create(&self.context)?;
        }
        record::check(request, &objects, &self.targets)?;
        timed(Phase::Draws, || {
            let buffer = self.batch.record(&mut self.commands)?;
            let (device, targets) = (&self.context.device, &mut self.targets);
            let recorded = record::draw(device, buffer, request, &objects, targets);
            // Even after an error, the commands that were recorded use them.
            self.batch.hold(objects, load);
            recorded
        })
    }

    /// Submits the batch, waits for it and releases what it used. Answers its counted draw's
    /// samples; such a draw is its batch's only one.
    fn end_batch(&mut self, why: Flush) -> Result<Option<u64>, Error> {
        if !self.batch.is_open() {
            return Ok(None);
        }
        let finish = || self.batch.finish(&mut self.commands);
        let (draws, finished, timing) = timed(Phase::Batches, finish);
        flushes::add(why, draws.len());
        if let Some(timing) = timing {
            batch_times::add(why, timing);
        }
        let mut passed = Ok(None);
        if finished.is_ok() {
            for objects in &draws {
                if let Some(count) = &objects.rectangles {
                    passed = passed.and_then(|found| count.check().map(|()| found));
                }
                if let Some(samples) = &objects.samples {
                    passed = passed.and_then(|_| samples.count().map(Some));
                }
            }
        }
        timed(Phase::Releases, || drop(draws));
        // Nothing uses the places any more: the batch has ended, even when it failed.
        self.held.memory.restart();
        finished.and(passed)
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
#[path = "tests/requests.rs"]
mod requests;
