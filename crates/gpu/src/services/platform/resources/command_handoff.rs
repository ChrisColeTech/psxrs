//! A render batch's submit made on the stream's submit thread (`docs/waves/REC-FL.md`,
//! change 1). MoltenVK encodes a command buffer to Metal inside `vkQueueSubmit`, on the
//! calling thread: for a draw batch, the recorder, which records nothing meanwhile. Its
//! prefilling (encoding at `vkEndCommandBuffer`) is off on this device: MoltenVK prefills
//! nothing where an update-after-bind feature is on, which the kept tables need. So the batch's
//! place in the stream's order is reserved on the recorder (`Queue::reserve`) and its submit
//! is made on one thread, in the order reserved, while the recorder records the next batch.
//! Every other use of the queue waits until it is made (`Queue::settled`), so submissions
//! reach the device in the stream's order, as before.

use std::sync::mpsc::{Sender, channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::chain::Parts;
use super::{Commands, Done, Error, vk, vk_error};
use crate::services::platform::context::Context;
use crate::services::platform::queue::Chain;

type Job = Box<dyn FnOnce() + Send>;

/// The submit thread's queue of jobs, started at the first use.
fn submitter() -> &'static Mutex<Sender<Job>> {
    static SUBMITTER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    SUBMITTER.get_or_init(|| {
        let (jobs, received) = channel::<Job>();
        let thread = std::thread::Builder::new().name("gpu-submit".into());
        // A thread that can't start leaves the jobs unreceived: each send then fails by name.
        let _ = thread.spawn(move || received.into_iter().for_each(|job| job()));
        Mutex::new(jobs)
    })
}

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

/// The reserved submission, on the submit thread. One that fails is replaced by an empty one
/// that signals its fence and its place in the order, so nothing waits for it forever.
fn submit_reserved(
    context: &Context,
    chain: Chain,
    buffers: [vk::CommandBuffer; 2],
    fence: vk::Fence,
) -> Result<(), Error> {
    let [early, main] = buffers;
    let early = (early != vk::CommandBuffer::null()).then_some(early);
    let device = &context.device;
    context.queue.submit_reserved(chain, |queue| {
        let parts = (chain, None, None);
        let sent = submit(device, queue, parts, early, &[main], fence);
        sent.map_err(|error| {
            let emptied = submit(device, queue, parts, None, &[], fence);
            let what = match emptied {
                Ok(()) => "queue submit (on the submit thread)",
                Err(_) => "queue submit and its empty replacement (on the submit thread)",
            };
            vk_error(what, error)
        })
    })
}

impl Commands {
    /// As `send` with no semaphores, the submit made on the submit thread; a failure is
    /// reported by the next `check` or wait.
    pub fn send_ahead(&mut self) -> Result<Done, Error> {
        self.check()?;
        if let Some(timestamps) = &self.timestamps {
            timestamps.stop(&self.context.device, self.buffer);
        }
        self.end()?;
        let done = self.fence.arm()?;
        self.pending = Some(done.clone());
        let early = self
            .early
            .filter(|_| std::mem::take(&mut self.early_recorded));
        let context = Arc::clone(&self.context);
        let reserved = context.queue.reserve(&context.device);
        let chain = reserved.inspect_err(|_| self.fail_sent())?;
        let buffers = [early.unwrap_or_default(), self.buffer];
        let fence = self.fence.handle;
        let (answer, answered) = sync_channel(1);
        let job: Job = Box::new(move || {
            let _ = answer.send(submit_reserved(&context, chain, buffers, fence));
        });
        let jobs = submitter().lock().unwrap_or_else(PoisonError::into_inner);
        // Without the thread the submit is made here, as `send` makes it: the reservation is
        // made either way, or every later use of the queue would wait for it.
        if let Err(unsent) = jobs.send(job) {
            (unsent.0)();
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
        let made = answered.recv().unwrap_or_else(|_| dropped());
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
