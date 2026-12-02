//! Draws recorded into one command buffer, and submitted and waited for together. **Nothing
//! is in flight while the next draws are recorded.** A draw's objects stay here until its
//! batch has finished, so nothing it uses is destroyed or reused early.
//!
//! When a batch must end: `docs/waves/BATCH.md`, "Flush rules".

use ash::vk;

use super::objects::DrawObjects;
use crate::constants::{BATCH_BYTES, BATCH_DRAWS, BATCH_IMAGES, BATCH_SAMPLERS};
use crate::model::Error;
use crate::services::platform::resources::Commands;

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
        self.draws >= BATCH_DRAWS
            || self.samplers >= BATCH_SAMPLERS
            || self.images >= BATCH_IMAGES
            || self.bytes >= BATCH_BYTES
    }
}

pub(super) struct Batch {
    pub draws: Vec<DrawObjects>,
    load: Load,
    open: bool,
    /// How many draws each batch that ended had.
    #[cfg(test)]
    pub ended: Vec<usize>,
}

impl Batch {
    pub fn new() -> Self {
        Self {
            draws: Vec::new(),
            load: Load::default(),
            open: false,
            #[cfg(test)]
            ended: Vec::new(),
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

    /// Submits the draws and waits for them. Whether or not that works, none is still
    /// running when this returns them, and the batch is empty.
    pub fn finish(&mut self, commands: &mut Commands) -> (Vec<DrawObjects>, Result<(), Error>) {
        let submitted = commands.submit(None, None);
        self.open = false;
        self.load = Load::default();
        #[cfg(test)]
        self.ended.push(self.draws.len());
        (std::mem::take(&mut self.draws), submitted)
    }
}

#[cfg(test)]
#[path = "tests/batch.rs"]
mod tests;
