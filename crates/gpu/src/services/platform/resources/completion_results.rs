//! A generation's results proof (`Done`): its work's end on the stream's timeline where the
//! submit named it (`Fence::joined_to`), else its fence. A reader of what the device wrote
//! waits for this, not for the submissions joined after it nor for the driver's completion
//! handlers (docs/waves/FEED-FL.md, change 1). Vulkan 1.3, "Semaphore Waiting": a host wait on
//! a timeline value has the memory dependency a fence wait has.

use std::time::{Duration, Instant};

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

/// How long a wait for a timeline value only yields between its reads, then how long it
/// sleeps between them.
const YIELDING: Duration = Duration::from_micros(200);
const NAP: Duration = Duration::from_micros(20);

/// Waits until the timeline `semaphore` has reached `value`, reading its counter: on MoltenVK
/// `vkWaitSemaphores` is woken through a shared event's listener, which walk `feed-1-timeline`
/// measured slower than the fence it replaced (docs/waves/FEED-FL.md); the counter is the
/// event's value, read at once.
fn wait_timeline(device: &ash::Device, semaphore: vk::Semaphore, value: u64) -> Result<(), Error> {
    let started = Instant::now();
    loop {
        // SAFETY: the semaphore is the stream's live timeline, signalled by a submission made
        // (`Fence::named` waits until it is).
        let reached = unsafe { device.get_semaphore_counter_value(semaphore) };
        if reached.map_err(|error| vk_error("timeline wait", error))? >= value {
            return Ok(());
        }
        match started.elapsed() < YIELDING {
            true => std::thread::yield_now(),
            false => std::thread::sleep(NAP),
        }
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
