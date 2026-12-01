//! The PS5's graphics queue: `os::AgcQueue`, which only the AGC submit call uses. A buffer it is
//! given is gfx10, whatever its packets look like. The PS4's executor is never given one, since
//! it skips every `NOP` and would drop the flips.
//!
//! A buffer runs in order on the calling thread, before the submit returns. Draws are refused,
//! so no GPU work is ever outstanding: a release's value is written when its packet is reached.
//! The queue's own lock is the only one held. A flip takes the renderer and presenter locks, so
//! a draw (slice A5) must not be holding either of them when its buffer reaches a flip.
//!
//! The state carries over from one buffer to the next, until the frame ends
//! (`sceAgcSuspendPoint`). It then starts again. reference-matched: rps5e
//! `agc/pm4/queue.rs` (`FrameBoundary`), AnyPS5 `PacketExecution.cpp` (`resetGraphics`).

mod describe;
mod effects;
mod report;
mod state;

use std::sync::{Mutex, MutexGuard};

use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};

use crate::constants::HOST;
use crate::formats::gfx10::decode;
use crate::formats::pm4;
use crate::model::Error;
use crate::model::gfx10::Command;
use state::State;

pub struct Gfx10Queue {
    /// The state of the next buffer; `None` starts a frame.
    state: Mutex<Option<State>>,
}

impl Default for Gfx10Queue {
    fn default() -> Self {
        Self::new()
    }
}

/// What a run needs from outside the queue.
#[derive(Clone, Copy)]
struct Outside<'a> {
    display: &'a dyn AgcDisplay,
    memory: &'a dyn GuestAccess,
}

impl Gfx10Queue {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(None),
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
    effects::run(command, outside)
}

impl AgcQueue for Gfx10Queue {
    fn submit(
        &self,
        buffer: CommandBuffer,
        display: &dyn AgcDisplay,
        memory: &dyn GuestAccess,
    ) -> Result<(), RegistryError> {
        let mut held = self.lock()?;
        let refuse = |error: Error| {
            let name = format!("the gfx10 buffer at {:#x}", buffer.address);
            RegistryError::new(HOST, "gfx10 submit", format!("{name}: {error}"))
        };
        let mut bytes = vec![0; buffer.bytes as usize];
        memory.read(buffer.address, &mut bytes)?;
        let words = pm4::words(&bytes).map_err(refuse)?;
        let state = match &mut *held {
            Some(state) => state,
            empty => empty.insert(State::new().map_err(refuse)?),
        };
        run(&words, state, Outside { display, memory }).map_err(refuse)
    }

    fn frame_done(&self) -> Result<(), RegistryError> {
        *self.lock()? = None;
        Ok(())
    }
}
