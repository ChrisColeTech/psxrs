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
use crate::services::platform::context::vk_error;
use crate::services::platform::in_flight::probe;
use crate::services::platform::queue::Chain;

#[path = "command_joined.rs"]
mod joined;
use joined::{Message, Reserved, submitter};

/// One submission of the stream: the early recording first, if any, then the main one.
pub(super) fn submit(
    context: &crate::services::platform::context::Context,
    queue: vk::Queue,
    (chain, wait, signal): (Chain, Option<vk::Semaphore>, Option<vk::Semaphore>),
    early: Option<vk::CommandBuffer>,
    main: &[vk::CommandBuffer],
    fence: vk::Fence,
) -> Result<(), vk::Result> {
    let (device, chained) = (&context.device, context.queue.chained());
    let (early, buffers) = (early.map(|buffer| [buffer]), main);
    let parts = Parts::of(wait, signal, chain, early.is_some(), chained);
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
    let tracing = probe::enabled();
    if tracing && !buffers.is_empty() {
        probe::entering(buffers, chain, chained, early.is_some(), fence);
    }
    // SAFETY: arrays live through the call, the fence is armed and the queue lock covers it.
    let made = unsafe { device.queue_submit(queue, &submit, fence) };
    if tracing && buffers.is_empty() {
        probe::replacement(chain, fence, made);
    }
    if made.is_ok() {
        crate::services::platform::in_flight::submitted(buffers);
    } else if tracing && let Err(error) = made {
        probe::failed(buffers, error);
    }
    made
}

/// One reservation submitted alone, as the queue does without joining (`Queue::joins`): its
/// early recording and its main one, its own fence, which proves it. One that fails is
/// replaced by an empty one that signals its fence and its place in the order.
fn apart(job: Reserved) {
    let [early, main] = job.buffers;
    let early = (early != vk::CommandBuffer::null()).then_some(early);
    let (context, chain, fence) = (&job.context, job.chain, job.fence.0.handle);
    let made = context.queue.submit_reserved(chain, |queue| {
        let parts = (chain, None, None);
        crate::services::gpu_gaps::submitted();
        let sent = submit(context, queue, parts, early, &[main], fence);
        sent.map_err(|error| {
            let emptied = submit(context, queue, parts, None, &[], fence);
            let what = match emptied {
                Ok(()) => "queue submit (on the submit thread)",
                Err(_) => "queue submit and its empty replacement (on the submit thread)",
            };
            vk_error(what, error)
        })
    });
    let _ = job.answer.send(made);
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
        let (done, proof) = self.fence.arm()?;
        let serial = self.fence.serial();
        self.pending = Some(done.clone());
        crate::services::platform::in_flight::sent(self.buffer, &done, proof);
        let early = self
            .early
            .filter(|_| std::mem::take(&mut self.early_recorded));
        let context = Arc::clone(&self.context);
        // Reserved and handed over under the queue's lock: it holds them in the order.
        let jobs = submitter().lock().unwrap_or_else(PoisonError::into_inner);
        let reserved = context.queue.reserve(&context.device);
        let chain: Chain = reserved.inspect_err(|_| self.fail_sent())?;
        // Apart, its own fence proves it, as before the queue joined (`Queue::joins`).
        let joins = context.queue.joins();
        if joins {
            self.fence.joining();
        }
        let buffers = [early.unwrap_or_default(), self.buffer];
        let (answer, answered) = sync_channel(1);
        let job = Reserved {
            context,
            chain,
            buffers,
            fence: (Arc::clone(&self.fence), serial),
            hold: hold && joins,
            joins,
            answer,
        };
        // Without the thread the submit is made here, alone: the reservation is made either
        // way, or every later use of the queue would wait for it.
        if let Err(unsent) = jobs.send(Message::Job(job))
            && let Message::Job(job) = unsent.0
        {
            joined::alone(job);
        }
        self.handed = Some((answered, joins));
        #[cfg(test)]
        {
            self.submissions += 1;
        }
        Ok(done)
    }

    /// Waits until a submit handed to the submit thread was made, and reports its failure.
    pub(in crate::services::platform) fn handed_over(&mut self) -> Result<(), Error> {
        let Some((answered, joins)) = self.handed.take() else {
            return Ok(());
        };
        let dropped = || Err(Error::Driver("the submit thread dropped a submit".into()));
        // One the thread holds is sent once it knows a thread waits; apart, none is held.
        let made = answered.try_recv().or_else(|_| {
            let _waiting = joins.then(crate::services::platform::resources::waiting);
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
