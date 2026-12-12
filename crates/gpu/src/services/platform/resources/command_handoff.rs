//! A render batch's submit made on the stream's submit thread (`docs/waves/REC-FL.md`,
//! change 1). MoltenVK encodes a command buffer to Metal inside `vkQueueSubmit`, on the
//! calling thread: for a draw batch, the recorder, which records nothing meanwhile. Its
//! prefilling (encoding at `vkEndCommandBuffer`) is off on this device: MoltenVK prefills
//! nothing where an update-after-bind feature is on, which the kept tables need. So the batch's
//! place in the stream's order is reserved on the recorder (`Queue::reserve`) and its submit
//! is made on one thread, in the order reserved, while the recorder records the next batch.
//! Every other use of the queue waits until it is made (`Queue::settled`), so submissions
//! reach the device in the stream's order, as before.

use std::sync::mpsc::sync_channel;
use std::sync::{Arc, PoisonError};

use super::chain::Parts;
use super::{Commands, Done, Error, vk};
use crate::services::platform::queue::Chain;

#[path = "command_joined.rs"]
mod joined;
use joined::{Message, Reserved, submitter};

/// One submission of the stream: the early recording first, if any, then the main one.
pub(super) fn submit(
    device: &ash::Device,
    queue: vk::Queue,
    (chain, wait, signal): (Chain, Option<vk::Semaphore>, Option<vk::Semaphore>),
    early: Option<vk::CommandBuffer>,
    main: &[vk::CommandBuffer],
    fence: vk::Fence,
) -> Result<(), vk::Result> {
    let early = early.map(|buffer| [buffer]);
    let parts = Parts::of(wait, signal, chain, early.is_some());
    let mut first_values =
        vk::TimelineSemaphoreSubmitInfo::default().wait_semaphore_values(&parts.first_values);
    let mut values = vk::TimelineSemaphoreSubmitInfo::default()
        .wait_semaphore_values(&parts.wait_values)
        .signal_semaphore_values(&parts.signal_values);
    let mut submit = Vec::with_capacity(2);
    if let Some(early) = &early {
        let first = vk::SubmitInfo::default()
            .command_buffers(early)
            .wait_semaphores(&parts.first_waits)
            .wait_dst_stage_mask(&parts.first_stages);
        submit.push(first.push_next(&mut first_values));
    }
    let main = vk::SubmitInfo::default()
        .command_buffers(main)
        .wait_semaphores(&parts.waits)
        .wait_dst_stage_mask(&parts.stages)
        .signal_semaphores(&parts.signals);
    submit.push(main.push_next(&mut values));
    // SAFETY: arrays live through the call, the fence is armed and the queue lock covers it.
    unsafe { device.queue_submit(queue, &submit, fence) }
}

/// Reserved submissions consecutive in the stream's order, each its place and its early (or
/// null) and main command buffers, as one `vkQueueSubmit` of one batch each: each waits for
/// the timeline's value before it and signals its own, the last one `fence` as well.
pub(super) fn submit_each(
    device: &ash::Device,
    queue: vk::Queue,
    each: &[(Chain, [vk::CommandBuffer; 2])],
    fence: vk::Fence,
) -> Result<(), vk::Result> {
    let stages = [vk::PipelineStageFlags::ALL_COMMANDS];
    let places: Vec<_> = each
        .iter()
        .map(|((timeline, before, after), _)| ([*timeline], [*before], [*after]))
        .collect();
    let buffers: Vec<Vec<_>> = each
        .iter()
        .map(|(_, buffers)| buffers.iter().copied())
        .map(|it| it.filter(|buffer| *buffer != vk::CommandBuffer::null()))
        .map(Iterator::collect)
        .collect();
    let mut values: Vec<_> = places
        .iter()
        .map(|(_, before, after)| {
            vk::TimelineSemaphoreSubmitInfo::default()
                .wait_semaphore_values(before)
                .signal_semaphore_values(after)
        })
        .collect();
    let submits: Vec<_> = (places.iter().zip(&buffers).zip(values.iter_mut()))
        .map(|(((timeline, _, _), buffers), values)| {
            vk::SubmitInfo::default()
                .command_buffers(buffers)
                .wait_semaphores(timeline)
                .wait_dst_stage_mask(&stages)
                .signal_semaphores(timeline)
                .push_next(values)
        })
        .collect();
    // SAFETY: arrays live through the call, the fence is armed and the reservation is this
    // thread's to submit (`Queue::submit_reserved`).
    unsafe { device.queue_submit(queue, &submits, fence) }
}

impl Commands {
    /// As `send` with no semaphores, the submit made on the submit thread, joined with the
    /// others reserved meanwhile (`command_joined.rs`). A failure is reported by the next
    /// `check` or wait.
    pub fn send_ahead(&mut self) -> Result<Done, Error> {
        self.hand_over(false)
    }

    /// As `send_ahead`, for a wave run: held for the draw batch after it, to go with it.
    pub fn send_held(&mut self) -> Result<Done, Error> {
        self.hand_over(true)
    }

    fn hand_over(&mut self, hold: bool) -> Result<Done, Error> {
        self.check()?;
        if let Some(timestamps) = &self.timestamps {
            timestamps.stop(&self.context.device, self.buffer);
        }
        self.end()?;
        let done = self.fence.arm()?;
        let serial = self.fence.serial();
        self.pending = Some(done.clone());
        let early = self
            .early
            .filter(|_| std::mem::take(&mut self.early_recorded));
        let context = Arc::clone(&self.context);
        // Reserved and handed over under the queue's lock: it holds them in the order.
        let jobs = submitter().lock().unwrap_or_else(PoisonError::into_inner);
        let reserved = context.queue.reserve(&context.device);
        let chain: Chain = reserved.inspect_err(|_| self.fail_sent())?;
        self.fence.joining();
        let buffers = [early.unwrap_or_default(), self.buffer];
        let (answer, answered) = sync_channel(1);
        let job = Reserved {
            context,
            chain,
            buffers,
            fence: (Arc::clone(&self.fence), serial),
            hold,
            answer,
        };
        // Without the thread the submit is made here, alone: the reservation is made either
        // way, or every later use of the queue would wait for it.
        if let Err(unsent) = jobs.send(Message::Job(job))
            && let Message::Job(job) = unsent.0
        {
            joined::alone(job);
        }
        self.handed = Some(answered);
        #[cfg(test)]
        {
            self.submissions += 1;
        }
        Ok(done)
    }

    /// Waits until a submit handed to the submit thread was made, and reports its failure.
    pub(super) fn handed_over(&mut self) -> Result<(), Error> {
        let Some(answered) = self.handed.take() else {
            return Ok(());
        };
        let dropped = || Err(Error::Driver("the submit thread dropped a submit".into()));
        // One the thread holds is sent once it knows a thread waits.
        let made = answered.try_recv().or_else(|_| {
            let _waiting = crate::services::platform::resources::waiting();
            answered.recv()
        });
        let made = made.unwrap_or_else(|_| dropped());
        made.inspect_err(|_| self.failed = true)
    }

    fn fail_sent(&mut self) {
        self.failed = true;
        self.fence.fail();
    }
}

#[cfg(test)]
#[path = "tests/command_handoff.rs"]
mod tests;
