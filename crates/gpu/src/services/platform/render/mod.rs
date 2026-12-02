//! The device side of a draw: one draw at a time recorded, submitted and waited for. Targets,
//! textures, pipelines and the buffer each draw puts its data in are kept between draws. A
//! draw's descriptor sets, views and samplers are made for it and released after it.

mod draw_memory;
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
mod targets;
mod textures;
mod zeros;

use std::collections::HashMap;
use std::sync::Arc;

use super::context::Context;
use super::resources::Commands;
use crate::constants::KEPT_PIPELINES;
use crate::model::Error;
use crate::services::kept::Kept;
use crate::services::phases::{Phase, timed};
use crate::services::renderer::request::DrawRequest;
use draw_memory::DrawMemory;
use layouts::Pipeline;
use objects::DrawObjects;
use pipeline_key::PipelineKey;
use samples::Samples;
use targets::Target;
use textures::Textures;

/// What draws share, besides the targets.
struct Held {
    textures: Textures,
    memory: DrawMemory,
    pipelines: Kept<PipelineKey, Pipeline>,
}

pub(crate) struct RenderDevice {
    targets: HashMap<u64, Target>,
    held: Held,
    commands: Commands,
    /// For new targets only, whose contents are set before any draw that uses them.
    fills: Commands,
    /// What a test fills each new target with before its zeros, so that no area is zero by
    /// chance.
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
                pipelines: Kept::new(KEPT_PIPELINES),
            },
            commands: Commands::create(context)?,
            fills: Commands::create(context)?,
            #[cfg(test)]
            dirty: None,
            context: Arc::clone(context),
        })
    }

    /// Executes one draw and waits for the device to finish it.
    pub fn draw(&mut self, request: &DrawRequest) -> Result<(), Error> {
        self.run(request, false).map(drop)
    }

    /// As `draw`, and answers how many samples passed its tests; `None` when the device can't
    /// count them exactly.
    pub fn draw_counting(&mut self, request: &DrawRequest) -> Result<Option<u64>, Error> {
        self.run(request, true)
    }

    fn run(&mut self, request: &DrawRequest, counting: bool) -> Result<Option<u64>, Error> {
        if let Some(color) = request.color {
            self.ensure(color, false)?;
        }
        if let Some(depth) = &request.depth {
            self.ensure(depth.target, true)?;
        }
        let mut objects =
            DrawObjects::build(&self.context, request, &self.targets, &mut self.held)?;
        if counting {
            objects.samples = Samples::create(&self.context)?;
        }
        let (context, targets) = (Arc::clone(&self.context), &mut self.targets);
        let drawn = timed(Phase::Draws, || {
            self.commands.run(None, None, |buffer| {
                record::draw(&context.device, buffer, request, &objects, targets)
            })
        });
        let counted = match (&drawn, &objects.rectangles) {
            (Ok(()), Some(count)) => count.check(request),
            _ => Ok(()),
        };
        let passed = match (&drawn, &objects.samples) {
            (Ok(()), Some(samples)) => samples.count().map(Some),
            _ => Ok(None),
        };
        timed(Phase::Releases, || drop(objects));
        drawn.and(counted).and(passed)
    }
}

#[cfg(test)]
#[path = "tests/depth_ranges.rs"]
mod depth_ranges;
#[cfg(test)]
#[path = "tests/requests.rs"]
mod requests;
