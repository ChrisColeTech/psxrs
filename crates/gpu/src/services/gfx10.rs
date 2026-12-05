//! The PS5's graphics queue: `os::AgcQueue`, which only the AGC submit call uses. A buffer it is
//! given is gfx10, whatever its packets look like. The PS4's executor is never given one, since
//! it skips every `NOP` and would drop the flips.
//!
//! A buffer runs in order on the calling thread, before the submit returns, with the buffers
//! its jumps call or chain to (`flow`). **Every draw has
//! finished on the device before a release, a wait, a safe-buffer wait or a flip runs, and
//! before the buffer ends** (`effects`, `device::finished`). A draw on a surface with HTILE
//! is alone and finished at its packet; any other joins the open batch. A write finishes
//! nothing, as on the PS4: no recorded draw reads guest memory.
//!
//! **Locks:** a buffer holds the queue's own. A draw, or a check of memory, also takes the
//! renderer's (a draw then takes the presenter's too) and lets them go before its packet is
//! done. A flip takes the same two, so none is held when its packet is reached.
//!
//! The state carries over from one buffer to the next, until the frame ends
//! (`sceAgcSuspendPoint`). It then starts again. reference-matched: rps5e
//! `agc/pm4/queue.rs` (`FrameBoundary`), AnyPS5 `PacketExecution.cpp` (`resetGraphics`).

mod checked;
mod counts;
mod describe;
mod device;
mod dispatch;
mod effects;
mod flow;
mod indirect;
mod queued;
mod report;
mod state;
mod submission;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use os::{AgcDisplay, GuestAccess, RegistryError};

use crate::formats::gfx10::decode;
use crate::model::Error;
use crate::model::gfx10::Command;
use crate::services::gfx10_times;
pub(crate) use checked::Checked;
use counts::Counts;
pub use counts::Gfx10Counts;
pub use device::HostSource;
use flow::{Flow, Frame};
pub(crate) use state::State;

/// The queue's state, shared with the buffers queued on the command thread (`queued.rs`).
pub(crate) struct Core {
    /// The state of the next buffer; `None` starts a frame.
    state: Mutex<Option<State>>,
    /// Each compute queue's state, by its id. A compute queue's registers stay set from one
    /// buffer to the next; the frame's end does not reset them (no reference does).
    compute: Mutex<BTreeMap<u32, Option<State>>>,
    /// Where draws run. Without one, a draw is refused.
    source: Option<Arc<dyn HostSource>>,
    /// The dispatches' modules and compute objects, for every queue.
    dispatches: dispatch::Dispatches,
    counts: Counts,
    /// How many points there have been where the CPU can act on what the GPU did, or the GPU
    /// on what the CPU did: the start of each buffer, and each command that does something
    /// outside the GPU (`step`).
    points: AtomicU64,
}

pub struct Gfx10Queue {
    core: Arc<Core>,
    /// The display and memory queued buffers use (`AgcQueue::attach`).
    attached: Mutex<Option<queued::Attached>>,
}

impl Default for Gfx10Queue {
    fn default() -> Self {
        Self::new()
    }
}

/// What a run needs from outside the queue. `memory` refuses what is in a render target, and
/// `guest` is the same memory without that check, for draws: they make their own, under the
/// renderer's lock, which this one would take again.
#[derive(Clone, Copy)]
struct Outside<'a> {
    display: &'a dyn AgcDisplay,
    memory: &'a dyn GuestAccess,
    guest: &'a dyn GuestAccess,
    source: Option<&'a dyn HostSource>,
    dispatches: &'a dispatch::Dispatches,
    counts: &'a Counts,
    points: &'a AtomicU64,
}

impl Gfx10Queue {
    /// A queue with no device: it runs everything but draws.
    pub fn new() -> Self {
        Self::with(None)
    }

    /// A queue whose draws run on this host. It must be the one the flips go to.
    pub fn drawing(source: Arc<dyn HostSource>) -> Self {
        Self::with(Some(source))
    }

    fn with(source: Option<Arc<dyn HostSource>>) -> Self {
        let core = Core {
            state: Mutex::new(None),
            compute: Mutex::new(BTreeMap::new()),
            source,
            dispatches: dispatch::Dispatches::default(),
            counts: Counts::default(),
            points: AtomicU64::new(0),
        };
        Self {
            core: Arc::new(core),
            attached: Mutex::new(None),
        }
    }

    /// What it has done so far.
    pub fn counts(&self) -> Gfx10Counts {
        self.core.counts.now()
    }
}

impl Core {
    fn lock(&self) -> Result<MutexGuard<'_, Option<State>>, RegistryError> {
        self.state.lock().map_err(|_| {
            RegistryError::new(
                crate::constants::HOST,
                "gfx10 queue",
                "the lock is poisoned",
            )
        })
    }
}

/// Runs the submitted buffer and every buffer its jumps lead to (`flow`).
fn run(first: Frame, state: &mut State, outside: Outside<'_>) -> Result<(), Error> {
    let mut frames = vec![first];
    while let Some(frame) = frames.last() {
        let offset = frame.offset;
        if offset >= frame.words.len() {
            frames.pop();
            continue;
        }
        let place = frame.place();
        let stop = |reason| Error::command(offset, place.named(reason));
        let (command, length) = decode(&frame.words, offset).map_err(stop)?;
        let flow = Flow::of(&command);
        if flow.is_none() {
            step(&command, state, outside).map_err(|reason| {
                if matches!(reason, Error::LifecycleStop(_)) {
                    return reason;
                }
                let rest = report::rest(&frame.words, offset, state.clone(), outside);
                Error::command(offset, place.named(format!("{reason}\n{rest}")))
            })?;
        }
        if let Some(top) = frames.last_mut() {
            top.offset += length;
        }
        if let Some(flow) = flow {
            flow::follow(flow, offset, &mut frames, outside).map_err(|reason| match reason {
                Error::LifecycleStop(_) => reason,
                _ => Error::command(offset, place.named(reason)),
            })?;
        }
    }
    Ok(())
}

fn step(command: &Command<'_>, state: &mut State, outside: Outside<'_>) -> Result<(), Error> {
    if state.apply(command, outside.memory)? {
        return Ok(());
    }
    match gfx10_times::part(command) {
        Some(part) => gfx10_times::timed(part, || act(command, state, outside))?,
        None => act(command, state, outside)?,
    }
    outside.counts.done(command);
    Ok(())
}

/// What a command does once the state has taken what it holds.
fn act(command: &Command<'_>, state: &mut State, outside: Outside<'_>) -> Result<(), Error> {
    if indirect::run(command, state, outside)? {
        return Ok(());
    }
    match *command {
        Command::Draw { source, count, .. } => device::draw(outside, state, source, count)?,
        Command::Nothing | Command::Ordering => {}
        // Any other is such a point, also one that is added later.
        _ => {
            outside.points.fetch_add(1, Ordering::Relaxed);
            effects::run(command, outside)?;
        }
    }
    Ok(())
}
