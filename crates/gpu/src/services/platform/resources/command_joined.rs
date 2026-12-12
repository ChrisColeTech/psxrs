//! The submit thread joins the submissions reserved in the stream's order
//! (`command_handoff.rs`) into one `vkQueueSubmit` (docs/waves/WAIT-FL.md, fewer submissions):
//! each `vkQueueSubmit` costs the device a gap of about half a millisecond on this driver while
//! Metal hands it to the kernel. What is reserved while the device still runs the last joined
//! submission is held; once the device has run it, or a thread waits (`command_waiters.rs`),
//! what is held goes, in its order, as one batch of command buffers that waits for the
//! timeline's value before the first, signals the last one's and signals the last one's fence,
//! which proves the others done too (`Fence::joined_to`). A wave run held alone waits for the
//! draw batch after it (up to `ALONE`), so that they go together.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

use super::submit;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use crate::services::platform::queue::Chain;
use crate::services::platform::resources::command_waiters::{waited, wake_with};
use crate::services::platform::resources::completion::{
    Fence, timeline_reached, timeline_wait_for,
};

/// The most reserved submissions joined into one.
const MOST: usize = 32;
/// How long a thread that holds submissions waits for the device to run the last joined one,
/// or for a wave run's batch, before it looks at what came meanwhile.
const LOOK: Duration = Duration::from_micros(100);
/// The longest a wave run is held for a draw batch to go with, while the device has nothing.
const ALONE: Duration = Duration::from_millis(1);

/// One reserved submission: its place in the order, its early and main command buffers (an
/// early one may be null), its fence, and where its answer goes. `hold`: a wave run, which
/// waits for the draw batch after it.
pub(super) struct Reserved {
    pub context: Arc<Context>,
    pub chain: Chain,
    pub buffers: [ash::vk::CommandBuffer; 2],
    /// Its fence and the generation armed for it.
    pub fence: (Arc<Fence>, u64),
    pub hold: bool,
    pub answer: SyncSender<Result<(), Error>>,
}

pub(super) enum Message {
    Job(Reserved),
    /// A thread waits (`command_waiters.rs`).
    Wake,
}

type Jobs = std::sync::mpsc::Sender<Message>;

/// The submit thread's queue, started at the first use. Its lock is held while a submission
/// is reserved and handed over, so the queue holds them in the order reserved.
pub(super) fn submitter() -> &'static Mutex<Jobs> {
    static SUBMITTER: OnceLock<Mutex<Jobs>> = OnceLock::new();
    SUBMITTER.get_or_init(|| {
        let (jobs, received) = channel::<Message>();
        let thread = std::thread::Builder::new().name("gpu-submit".into());
        // A thread that can't start leaves the jobs unreceived: each send then fails by name.
        if thread.spawn(move || run(&received)).is_ok() {
            let waker = jobs.clone();
            wake_with(Box::new(move || drop(waker.send(Message::Wake))));
        }
        Mutex::new(jobs)
    })
}

/// The last joined submission's device, timeline and value.
type Flight = (Weak<Context>, ash::vk::Semaphore, u64);

fn run(received: &Receiver<Message>) {
    let mut held: Vec<Reserved> = Vec::new();
    let mut since = Instant::now();
    let mut flight: Option<Flight> = None;
    loop {
        match next(received, !held.is_empty(), flight.as_ref()) {
            Ok(Message::Job(job)) => {
                if !held.is_empty() && (!follows(&held, &job) || held.len() >= MOST) {
                    flight = Some(joined(std::mem::take(&mut held)));
                }
                if held.is_empty() {
                    since = Instant::now();
                }
                held.push(job);
            }
            Ok(Message::Wake) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                if !held.is_empty() {
                    joined(held);
                }
                return;
            }
        }
        if !held.is_empty() && due(&held, flight.as_ref(), since) {
            flight = Some(joined(std::mem::take(&mut held)));
        }
    }
}

/// The next message, waited for while nothing is `held`. Else, while the device runs the last
/// joined submission, what came after waiting up to `LOOK` for it to end; or after `LOOK`.
fn next(
    received: &Receiver<Message>,
    held: bool,
    flight: Option<&Flight>,
) -> Result<Message, RecvTimeoutError> {
    if !held {
        return received.recv().map_err(|_| RecvTimeoutError::Disconnected);
    }
    let running = flight.and_then(|(context, timeline, value)| {
        let context = context.upgrade()?;
        let ran = timeline_reached(&context.device, *timeline, *value);
        (!ran).then_some((context, (*timeline, *value)))
    });
    let Some((context, last)) = running else {
        return received.recv_timeout(LOOK);
    };
    timeline_wait_for(&context.device, last, LOOK);
    received.try_recv().map_err(|error| match error {
        TryRecvError::Empty => RecvTimeoutError::Timeout,
        TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
    })
}

/// Whether what is held goes now: a thread waits, or the device has run the last joined
/// submission (of a device that is gone, a test's, nothing runs) and a draw batch is held or
/// the wave runs held have waited `ALONE`.
fn due(held: &[Reserved], flight: Option<&Flight>, since: Instant) -> bool {
    if waited() {
        return true;
    }
    let ran = flight.is_none_or(|(context, timeline, value)| {
        let context = context.upgrade();
        context.is_none_or(|it| timeline_reached(&it.device, *timeline, *value))
    });
    ran && (held.iter().any(|job| !job.hold) || since.elapsed() >= ALONE)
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
fn joined(group: Vec<Reserved>) -> Flight {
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
