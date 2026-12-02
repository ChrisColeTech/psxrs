//! The device side of a draw: recorded with others and submitted with them (`record`), or
//! alone (`draw`). Targets, textures, pipelines, the buffers that draws put their data in and
//! the device's copies of kept vertex streams are kept between batches. A draw's descriptor
//! sets, views and samplers are made for it, and released when its batch has finished.

mod batch;
mod draw_memory;
mod flight;
mod held;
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
mod sending;
mod sets;
mod stream_buffers;
mod targets;
mod texture_limits;
mod textures;
mod zeros;

use std::collections::HashMap;
use std::sync::Arc;

use super::{context::Context, resources::Commands};
use crate::model::Error;
use crate::services::draws_done::DrawsDone;
use crate::services::flushes::Flush;
use crate::services::phases::{Phase, timed};
use crate::services::renderer::request::{DrawRequest, TextureKey};
use batch::Batch;
use flight::Flight;
use held::Held;
pub(crate) use kept_texture::KeptTexture;
use objects::DrawObjects;
use samples::Samples;
use targets::Target;

pub(crate) struct RenderDevice {
    /// First, so it is dropped first: its batches' fences are waited for before anything
    /// they use is destroyed.
    flight: Flight,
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
            flight: Flight::create(context)?,
            targets: HashMap::new(),
            held: Held::create(context)?,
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
    /// latest. A draw that is refused leaves the ones before it as they were. A full batch is
    /// submitted, and the next draws are recorded while it runs.
    pub fn record(&mut self, request: &DrawRequest) -> Result<(), Error> {
        self.add(request, false)?;
        match self.batch.is_full() || self.held.memory.is_full() {
            true => self.send(Flush::Full),
            false => Ok(()),
        }
    }

    /// Executes every recorded draw and waits for the device to finish them, and every batch
    /// still in flight. It refuses once a submission has failed, even when nothing is
    /// recorded.
    pub fn finish(&mut self, why: Flush) -> Result<(), Error> {
        self.check()?;
        self.end_batch(why).map(drop)
    }

    /// The fences of the batches in flight, for waits from outside the renderer.
    pub fn drawing(&self) -> Arc<dyn DrawsDone> {
        Arc::clone(&self.flight.fences) as Arc<dyn DrawsDone>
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
#[path = "tests/flight.rs"]
mod flight_tests;
#[cfg(test)]
#[path = "tests/requests.rs"]
mod requests;
