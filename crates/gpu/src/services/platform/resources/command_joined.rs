//! The submit thread joins the submissions reserved in the stream's order
//! (`command_handoff.rs`) into one `vkQueueSubmit` (docs/waves/WAIT-FL.md, fewer submissions):
//! each `vkQueueSubmit` costs the device a gap of about half a millisecond on this driver while
//! Metal hands it to the kernel. While the device has `AHEAD` joined submissions to run, the
//! next waits, and those reserved meanwhile go with it, in their order, as one batch of command
//! buffers that waits for the timeline's value before the first, signals the last one's and
//! signals the last one's fence, which proves the others done too (`Fence::joined_to`).

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use super::submit;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::queue::Chain;
use crate::services::platform::resources::completion::{Fence, timeline_reached, timeline_wait};

/// Joined submissions the device may have before the next waits for the oldest to end.
const AHEAD: usize = 2;
/// The most reserved submissions joined into one.
const MOST: usize = 32;

/// One reserved submission: its place in the order, its early and main command buffers (an
/// early one may be null), and where its answer goes.
pub(super) struct Reserved {
    pub context: Arc<Context>,
    pub chain: Chain,
    pub buffers: [ash::vk::CommandBuffer; 2],
    /// Its fence and the generation armed for it.
    pub fence: (Arc<Fence>, u64),
    pub answer: SyncSender<Result<(), Error>>,
}

/// The submit thread's queue, started at the first use. Its lock is held while a submission
/// is reserved and handed over, so the queue holds them in the order reserved.
pub(super) fn submitter() -> &'static Mutex<Sender<Reserved>> {
    static SUBMITTER: OnceLock<Mutex<Sender<Reserved>>> = OnceLock::new();
    SUBMITTER.get_or_init(|| {
        let (jobs, received) = channel::<Reserved>();
        let thread = std::thread::Builder::new().name("gpu-submit".into());
        // A thread that can't start leaves the jobs unreceived: each send then fails by name.
        let _ = thread.spawn(move || run(&received));
        Mutex::new(jobs)
    })
}

fn run(received: &Receiver<Reserved>) {
    let mut flight: VecDeque<(Weak<Context>, ash::vk::Semaphore, u64)> = VecDeque::new();
    let mut next: Option<Reserved> = None;
    loop {
        let first = match next.take() {
            Some(first) => first,
            None => match received.recv() {
                Ok(first) => first,
                Err(_) => return,
            },
        };
        // A device that is gone has nothing in flight (a test's, dropped).
        flight.retain(|(context, timeline, value)| {
            context
                .upgrade()
                .is_some_and(|it| !timeline_reached(&it.device, *timeline, *value))
        });
        while flight.len() >= AHEAD {
            let oldest = flight.pop_front();
            if let Some((context, timeline, value)) = oldest
                && let Some(context) = context.upgrade()
            {
                // A wait that fails is the device's: the submissions' own waits report it.
                let _ = timeline_wait(&context.device, timeline, value);
            }
        }
        let mut group = vec![first];
        while group.len() < MOST && next.is_none() {
            match received.try_recv() {
                Ok(more) if follows(&group, &more) => group.push(more),
                Ok(other) => next = Some(other),
                Err(_) => break,
            }
        }
        flight.push_back(joined(group));
    }
}

/// Whether `more` is the next place on the same device's timeline as the group's last: one of
/// another device (a test's) or after a gap goes on its own.
fn follows(group: &[Reserved], more: &Reserved) -> bool {
    group.last().is_some_and(|last| {
        Arc::ptr_eq(&last.context, &more.context)
            && last.chain.0 == more.chain.0
            && last.chain.2 == more.chain.1
    })
}

/// A reserved submission made on the calling thread, with no submit thread.
pub(super) fn alone(job: Reserved) {
    joined(vec![job]);
}

/// Submits `group`, consecutive in the order, as one; answers each. One that fails is
/// replaced by an empty one that signals the last place, so nothing waits for it forever.
fn joined(group: Vec<Reserved>) -> (Weak<Context>, ash::vk::Semaphore, u64) {
    let context = Arc::clone(&group[0].context);
    let (timeline, before, _) = group[0].chain;
    let after = group.last().map_or(before, |last| last.chain.2);
    let chain = (timeline, before, after);
    let buffers: Vec<_> = (group.iter().flat_map(|job| job.buffers))
        .filter(|buffer| *buffer != ash::vk::CommandBuffer::null())
        .collect();
    let device = &context.device;
    // The last one's fence is the submission's; the others' generations are proved by it.
    let last = group.last().map(|job| job.fence.clone());
    let fence = last
        .as_ref()
        .map_or_else(ash::vk::Fence::null, |it| it.0.handle);
    let made = context.queue.submit_reserved(chain, |queue| {
        let parts = (chain, None, None);
        crate::services::gpu_gaps::submitted();
        let sent = submit(device, queue, parts, None, &buffers, fence);
        sent.map_err(|error| {
            let emptied = submit(device, queue, parts, None, &[], fence);
            let what = match emptied {
                Ok(()) => "queue submit (on the submit thread)",
                Err(_) => "queue submit and its empty replacement (on the submit thread)",
            };
            vk_error(what, error).to_string()
        })
    });
    let count = group.len();
    for (at, job) in group.into_iter().enumerate() {
        job.fence
            .0
            .joined_to(last.clone().filter(|_| at + 1 < count));
        let _ = job.answer.send(made.clone().map_err(Error::Driver));
    }
    (Arc::downgrade(&context), timeline, after)
}

#[cfg(test)]
#[path = "tests/command_joined.rs"]
mod tests;
