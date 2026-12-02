//! Batches that were submitted and not yet waited for. **At most one is in flight while the
//! next is recorded:** there are two command buffers and two draw-memory rings, and a batch's
//! buffer, ring and objects are used again or released only after its fence has signalled.
//!
//! When a batch must be waited for: `docs/waves/BATCH.md`, "Flush rules".

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ash::vk;

use super::draw_memory::DrawMemory;
use super::objects::DrawObjects;
use crate::model::Error;
use crate::services::draws_done::DrawsDone;
use crate::services::flushes::Flush;
use crate::services::phases::{Phase, timed};
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::resources::Commands;

/// A batch on the device: its command buffer, the ring its draws put their data in, what they
/// use, and why it ended.
pub(super) struct Sent {
    // Dropped first: dropping a buffer that is still sent waits for its fence.
    pub commands: Commands,
    pub memory: DrawMemory,
    pub draws: Vec<DrawObjects>,
    pub why: Flush,
}

pub(super) struct Flight {
    /// In the order they were submitted.
    pub sent: VecDeque<Sent>,
    /// A command buffer and a ring that nothing uses.
    pub spare: Option<(Commands, DrawMemory)>,
    pub fences: Arc<Fences>,
    /// A submission or its wait failed: the device refuses all later work.
    pub failed: bool,
}

impl Flight {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        Ok(Self {
            sent: VecDeque::new(),
            spare: Some((Commands::create(context)?, DrawMemory::create(context))),
            fences: Arc::new(Fences {
                context: Arc::clone(context),
                open: Mutex::new(Vec::new()),
            }),
            failed: false,
        })
    }

    /// Adds a batch that was just submitted.
    pub fn add(&mut self, sent: Sent) -> Result<(), Error> {
        self.fences.open()?.push(sent.commands.fence());
        self.sent.push_back(sent);
        Ok(())
    }

    /// The batch submitted first, taken out: its fence is no longer waited for by `Fences`,
    /// so the caller may wait for it and reset it.
    pub fn oldest(&mut self) -> Result<Option<Sent>, Error> {
        let Some(sent) = self.sent.pop_front() else {
            return Ok(None);
        };
        let fence = sent.commands.fence();
        self.fences.open()?.retain(|open| *open != fence);
        Ok(Some(sent))
    }
}

/// The fences of the batches in flight, so that guest memory a deferred write will change can
/// wait for the draws before it from outside the renderer.
pub(crate) struct Fences {
    context: Arc<Context>,
    open: Mutex<Vec<vk::Fence>>,
}

impl Fences {
    fn open(&self) -> Result<std::sync::MutexGuard<'_, Vec<vk::Fence>>, Error> {
        self.open
            .lock()
            .map_err(|_| Error::Driver("the fences' lock is poisoned".into()))
    }
}

impl DrawsDone for Fences {
    fn idle(&self) -> bool {
        self.open().is_ok_and(|open| open.is_empty())
    }

    /// Waits without resetting: the renderer resets each fence when it takes its batch back.
    /// A wait counts as one of the batches phase's.
    fn wait(&self) -> Result<(), Error> {
        let open = self.open()?;
        if open.is_empty() {
            return Ok(());
        }
        let device = &self.context.device;
        let wait = || {
            // SAFETY: each fence was given to a submit and is reset only after it is taken out
            // of this list, which this lock keeps from happening during the wait.
            unsafe { device.wait_for_fences(&open, true, u64::MAX) }
        };
        timed(Phase::Batches, wait).map_err(|error| vk_error("fence wait", error))
    }
}
