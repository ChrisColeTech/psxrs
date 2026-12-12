//! Draws recorded into one command buffer. Submission transfers their owners to a completion
//! slot, or waits synchronously. Recording the next batch cannot recycle a pending slot.
//!
//! When a batch must end: `docs/waves/BATCH.md`, "Flush rules".

use ash::vk;

use super::objects::DrawObjects;
use crate::constants::{BATCH_BYTES, BATCH_IMAGES, BATCH_SAMPLERS};
use crate::model::Error;
use crate::services::batch_times::Timing;
use crate::services::phases::{Phase, timed};
use crate::services::platform::resources::{Commands, Step};

/// What a batch holds until it has finished.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Load {
    pub draws: usize,
    pub samplers: usize,
    /// Parts of targets, and textures made since the batch began: each has memory of its own.
    pub images: usize,
    /// The draws' data and those images.
    pub bytes: u64,
}

impl Load {
    pub fn add(&mut self, other: Self) {
        self.draws += other.draws;
        self.samplers += other.samplers;
        self.images += other.images;
        self.bytes += other.bytes;
    }

    /// Whether the batch ends with the draw that brought it here. The limits are far enough
    /// below the device's for that one draw to be past them.
    pub fn is_full(&self) -> bool {
        self.draws >= crate::services::renderer::draw_trace::once::batch_draws()
            || self.samplers >= BATCH_SAMPLERS
            || self.images >= BATCH_IMAGES
            || self.bytes >= BATCH_BYTES
    }
}

pub(super) struct Batch {
    pub draws: Vec<DrawObjects>,
    load: Load,
    open: bool,
    /// The render pass its last draws are in, open until a draw or the batch's end closes it.
    pub pass: super::pass::Pass,
    /// How many draws each batch that ended had, and the times of each that was submitted.
    #[cfg(test)]
    pub ended: Vec<usize>,
    #[cfg(test)]
    pub timed: Vec<Timing>,
}

/// A finished batch's draws, whether its submit worked, and its times when it did.
pub(super) type Finished = (Vec<DrawObjects>, Result<(), Error>, Option<Timing>);

impl Batch {
    pub fn new() -> Self {
        Self {
            draws: Vec::new(),
            load: Load::default(),
            open: false,
            pass: super::pass::Pass::default(),
            #[cfg(test)]
            ended: Vec::new(),
            #[cfg(test)]
            timed: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn is_full(&self) -> bool {
        self.load.is_full()
    }

    /// The batch's command buffer, which is recording.
    pub fn record(&mut self, commands: &mut Commands) -> Result<vk::CommandBuffer, Error> {
        if !self.open {
            // A wait for the driver to be done with the buffer is a wait for a sent batch.
            if !commands.sent_done() {
                timed(Phase::BatchWaits, || commands.settle())?;
            }
            commands.begin()?;
            self.open = true;
        }
        Ok(commands.buffer)
    }

    /// Holds what a draw uses, recorded whole or in part.
    pub fn hold(&mut self, objects: DrawObjects, load: Load) {
        self.draws.push(objects);
        self.load.add(load);
    }

    /// Submits and waits, timed apart. An error is not completion: the caller quarantines the
    /// returned owners.
    pub fn finish(&mut self, device: &ash::Device, commands: &mut Commands) -> Finished {
        self.pass.close(device, commands.buffer);
        let submitted = commands.submit_timed(None, None, |step, work| match step {
            Step::Send => timed(Phase::Batches, work),
            Step::Wait => timed(Phase::BatchWaits, work),
        });
        let timing = commands.take_timing();
        #[cfg(test)]
        self.timed.extend(timing);
        (self.end(), submitted, timing)
    }

    /// Transfer owners only after submission has an owner, or into the synchronous retirement path.
    pub fn end(&mut self) -> Vec<DrawObjects> {
        self.open = false;
        // Closed before any submit (`finish`, `flight::send`); a discarded buffer's is forgotten.
        self.pass.forget();
        self.load = Load::default();
        #[cfg(test)]
        self.ended.push(self.draws.len());
        std::mem::take(&mut self.draws)
    }
}

#[cfg(test)]
#[path = "tests/batch.rs"]
mod tests;
