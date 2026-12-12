//! A batch sent for a label ends with an event the device sets when it passes it, and the
//! label's proof is done once that event is set (docs/waves/ISSREF.md item 5): on MoltenVK the
//! batch's fence is signalled only after the command buffer's completion handlers have run,
//! later than the device passed the label. Chosen from the driver at the device's creation
//! (`Context::lands_by_event`); elsewhere the proof is the fence's, as before.
//!
//! An event belongs to a batch's slot as its command buffer does: it is reset, and used again,
//! only once that slot is retired, after its fence (`flight.rs`). A proof holds its event, so
//! the event outlives every proof that looks at it.

use std::sync::Arc;
use std::time::Duration;

use ash::vk;

use crate::model::Error;
use crate::services::completion::{Completion, Done};
use crate::services::flushes::Flush;
use crate::services::platform::context::{Context, vk_error};

/// Between two looks while waiting, after `SPINS` looks that only yield.
pub(super) const LOOK: Duration = Duration::from_micros(20);
const SPINS: u32 = 64;

/// Whether a batch sent for `why` ends with an event: a label's, on a device that lands by
/// event.
pub(super) fn marks(lands_by_event: bool, why: Flush) -> bool {
    lands_by_event && matches!(why, Flush::EndOfPipe | Flush::EndOfShader)
}

/// Ends the recording batch, sent for `why`, with the setting of `held` (made the first time),
/// when it is a label's on a device that lands by event: answers the event set.
pub(super) fn mark(
    context: &Arc<Context>,
    held: &mut Option<Arc<LabelEvent>>,
    buffer: vk::CommandBuffer,
    why: Flush,
) -> Result<Option<Arc<LabelEvent>>, Error> {
    if !marks(context.lands_by_event, why) {
        return Ok(None);
    }
    let event = match held {
        Some(event) => Arc::clone(event),
        None => Arc::clone(held.insert(LabelEvent::create(context)?)),
    };
    event.record(buffer);
    Ok(Some(event))
}

/// The batch's proof, done as soon as the device passed `marked` when there is one.
pub(super) fn proof(marked: Option<Arc<LabelEvent>>, batch: Done) -> Done {
    match marked {
        Some(event) => Marked::proof(event, batch),
        None => batch,
    }
}

/// What says the device has passed a point.
pub(super) trait Passed: Send + Sync {
    fn passed(&self) -> bool;
}

pub(super) struct LabelEvent {
    context: Arc<Context>,
    handle: vk::Event,
}

impl LabelEvent {
    pub fn create(context: &Arc<Context>) -> Result<Arc<Self>, Error> {
        // SAFETY: an ordinary event of this device, destroyed when its last owner drops.
        let handle =
            unsafe { (context.device).create_event(&vk::EventCreateInfo::default(), None) }
                .map_err(|error| vk_error("event creation", error))?;
        let context = Arc::clone(context);
        Ok(Arc::new(Self { context, handle }))
    }

    /// Records the event's setting at the end of `buffer`, outside any render pass: set once
    /// the device has ended every command before it.
    pub fn record(&self, buffer: vk::CommandBuffer) {
        let stage = vk::PipelineStageFlags::ALL_COMMANDS;
        // SAFETY: buffer is recording, outside a render pass; the event lives while the
        // buffer's slot does.
        unsafe { (self.context.device).cmd_set_event(buffer, self.handle, stage) };
    }

    /// Unset again for the slot's next batch: only after the batch that set it has ended.
    pub fn reset(&self) -> Result<(), Error> {
        // SAFETY: the batch that sets it has ended (its slot is retired).
        unsafe { (self.context.device).reset_event(self.handle) }
            .map_err(|error| vk_error("event reset", error))
    }
}

impl Passed for LabelEvent {
    fn passed(&self) -> bool {
        // SAFETY: the event is this device's and alive while self is.
        let status = unsafe { (self.context.device).get_event_status(self.handle) };
        status.unwrap_or(false)
    }
}

impl Drop for LabelEvent {
    fn drop(&mut self) {
        // SAFETY: the last owner: its slot is gone, so no batch that sets it is in flight.
        unsafe { (self.context.device).destroy_event(self.handle, None) };
    }
}

/// A label's proof: done when the device passed its event, or when its batch's own proof is
/// (done, or failed: then that one's wait says so).
pub(super) struct Marked {
    pub event: Arc<dyn Passed>,
    pub batch: Done,
}

impl Marked {
    pub fn proof(event: Arc<dyn Passed>, batch: Done) -> Done {
        Done::new(Arc::new(Self { event, batch }), 0)
    }
}

impl Completion for Marked {
    fn wait(&self, _: u64) -> Result<(), Error> {
        if self.event.passed() {
            return Ok(());
        }
        // The batch reaches the device's queue first, and no submission is held meanwhile.
        self.batch.sent()?;
        let _waiting = crate::services::platform::resources::waiting();
        let mut spins = 0;
        loop {
            if self.event.passed() {
                return Ok(());
            }
            if self.batch.is_done() {
                return self.batch.wait();
            }
            spins += 1;
            if spins < SPINS {
                std::thread::yield_now();
            } else {
                std::thread::sleep(LOOK);
            }
        }
    }

    fn is_done(&self, _: u64) -> bool {
        self.event.passed() || self.batch.is_done()
    }

    fn sent(&self, _: u64) -> Result<(), Error> {
        self.batch.sent()
    }

    fn look(&self) -> Option<Duration> {
        Some(LOOK)
    }
}

#[cfg(test)]
#[path = "tests/label_event.rs"]
mod tests;
