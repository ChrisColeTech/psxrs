//! A generation's results proof (`Done`): its work's end on the stream's timeline where the
//! submit named it (`Fence::joined_to`), else its fence. A reader of what the device wrote
//! waits for this, not for the submissions joined after it nor for the driver's completion
//! handlers (docs/waves/FEED-FL.md, change 1). Vulkan 1.3, "Semaphore Waiting": a host wait on
//! a timeline value has the memory dependency a fence wait has.

use ash::vk;

use super::{Fence, Named, Proxy};
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::Completion;
use crate::services::platform::context::vk_error;

/// Whether the timeline `semaphore` has reached `value`; an error is "not yet".
pub(in crate::services::platform::resources) fn timeline_reached(
    device: &ash::Device,
    semaphore: vk::Semaphore,
    value: u64,
) -> bool {
    // SAFETY: the semaphore is the stream's live timeline.
    unsafe { device.get_semaphore_counter_value(semaphore) }.is_ok_and(|reached| reached >= value)
}

/// Waits until the timeline `semaphore` has reached `value`. (Reading its counter in a loop
/// instead measured no different: walk `feed-1b-counter`, docs/waves/FEED-FL.md.)
fn wait_timeline(device: &ash::Device, semaphore: vk::Semaphore, value: u64) -> Result<(), Error> {
    let (semaphores, values) = ([semaphore], [value]);
    let info = vk::SemaphoreWaitInfo::default()
        .semaphores(&semaphores)
        .values(&values);
    // SAFETY: the semaphore is the stream's live timeline, signalled by a submission made
    // (`Fence::named` waits until it is); the arrays live through the call.
    unsafe { device.wait_semaphores(&info, u64::MAX) }
        .map_err(|error| vk_error("timeline wait", error))
}

impl Fence {
    /// Whether the generation last armed is proved by a timeline value, not its own fence.
    #[cfg(test)]
    pub fn by_timeline(&self) -> bool {
        self.named.lock().is_ok_and(|named| named.end.is_some())
    }
}

impl Completion for Fence {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))?;
        let Named { proxy, end } = self.named();
        match end {
            Some((semaphore, value)) => {
                let device = &self.context.device;
                state.reach(serial, || wait_timeline(device, semaphore, value))
            }
            None => state.wait(serial, || self.wait_fence(proxy)),
        }
    }

    fn is_done(&self, serial: u64) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        let named = self.named.lock().map(|it| it.clone());
        let pending = Named {
            proxy: Proxy::Pending,
            end: None,
        };
        let Named { proxy, end } = named.unwrap_or(pending);
        match end {
            Some((semaphore, value)) => state.poll_reached(serial, || {
                timeline_reached(&self.context.device, semaphore, value)
            }),
            None => state.poll(serial, || self.fence_signalled(proxy)),
        }
    }
}
