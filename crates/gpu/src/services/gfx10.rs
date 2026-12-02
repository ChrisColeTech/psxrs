//! The PS5's graphics queue: `os::AgcQueue`, which only the AGC submit call uses. A buffer it is
//! given is gfx10, whatever its packets look like. The PS4's executor is never given one, since
//! it skips every `NOP` and would drop the flips.
//!
//! A buffer runs in order on the calling thread, before the submit returns. **Every draw has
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
mod effects;
mod report;
mod state;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};

use crate::constants::HOST;
use crate::formats::gfx10::decode;
use crate::formats::pm4;
use crate::model::Error;
use crate::model::gfx10::Command;
use crate::services::gfx10_times::{self, Part};
pub(crate) use checked::Checked;
use counts::Counts;
pub use counts::Gfx10Counts;
pub use device::HostSource;
pub(crate) use state::State;

pub struct Gfx10Queue {
    /// The state of the next buffer; `None` starts a frame.
    state: Mutex<Option<State>>,
    /// Where draws run. Without one, a draw is refused.
    source: Option<Arc<dyn HostSource>>,
    counts: Counts,
    /// How many points there have been where the CPU can act on what the GPU did, or the GPU
    /// on what the CPU did: the start of each buffer, and each command that does something
    /// outside the GPU (`step`).
    points: AtomicU64,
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
    counts: &'a Counts,
    points: &'a AtomicU64,
}

impl Gfx10Queue {
    /// A queue with no device: it runs everything but draws.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(None),
            source: None,
            counts: Counts::default(),
            points: AtomicU64::new(0),
        }
    }

    /// What it has done so far.
    pub fn counts(&self) -> Gfx10Counts {
        self.counts.now()
    }

    /// A queue whose draws run on this host. It must be the one the flips go to.
    pub fn drawing(source: Arc<dyn HostSource>) -> Self {
        Self {
            source: Some(source),
            ..Self::new()
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Option<State>>, RegistryError> {
        self.state
            .lock()
            .map_err(|_| RegistryError::new(HOST, "gfx10 queue", "the lock is poisoned"))
    }
}

fn run(words: &[u32], state: &mut State, outside: Outside<'_>) -> Result<(), Error> {
    let mut offset = 0;
    while offset < words.len() {
        let stop = |reason| Error::command(offset, reason);
        let (command, length) = decode(words, offset).map_err(stop)?;
        step(&command, state, outside).map_err(|reason| {
            let rest = report::rest(words, offset, state.clone(), outside);
            Error::command(offset, format!("{reason}\n{rest}"))
        })?;
        offset += length;
    }
    Ok(())
}

fn step(command: &Command<'_>, state: &mut State, outside: Outside<'_>) -> Result<(), String> {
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
fn act(command: &Command<'_>, state: &State, outside: Outside<'_>) -> Result<(), String> {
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

impl AgcQueue for Gfx10Queue {
    fn submit(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        gfx10_times::timed(Part::Buffers, || self.execute(buffer, display, guest))
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        *self.lock()? = None;
        Ok(())
    }
}

impl Gfx10Queue {
    /// Runs one buffer to its end, or to the command that stops it.
    fn execute(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        guest: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let mut held = self.lock()?;
        crate::services::gfx10_textures::buffer_starts();
        self.counts.submitted();
        self.points.fetch_add(1, Ordering::Relaxed);
        let refuse = |error: Error| {
            let name = format!("the gfx10 buffer at {:#x}", buffer.address);
            RegistryError::new(HOST, "gfx10 submit", format!("{name}: {error}"))
        };
        let source = self.source.as_deref();
        let check = |address, bytes| device::check_memory(source, address, bytes);
        let memory = Checked::new(guest, &check);
        let mut bytes = vec![0; buffer.bytes as usize];
        memory.read(buffer.address, &mut bytes)?;
        let words = pm4::words(&bytes).map_err(refuse)?;
        let state = match &mut *held {
            Some(state) => state,
            empty => empty.insert(State::new().map_err(refuse)?),
        };
        let outside = Outside {
            display,
            memory: &memory,
            guest,
            source,
            counts: &self.counts,
            points: &self.points,
        };
        let ended = device::finished(run(&words, state, outside), source).map_err(refuse);
        self.counts.ended(ended.is_ok());
        ended
    }
}
