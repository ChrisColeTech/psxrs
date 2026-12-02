//! The PM4 executor: walks a command buffer's packets in order, keeps the register file and
//! the index state, hands each draw to a `Renderer`, and does the stream's CPU-visible work
//! itself (memory writes, fences, waits). A packet it does not execute stops the run with the
//! packet's name and word offset; nothing is skipped silently.
//! reference-matched: shadPS4Plus `video_core/amdgpu/liverpool.cpp:230-800` (what each packet
//! does), `pm4_cmds.h` (the packet layouts cited beside each handler).

mod constant_engine;
mod constant_packets;
mod deferred;
mod draws;
mod end_of_pipe;
mod memory;
mod pair;
mod remaining;
mod renderer;
mod transfers;

use os::{GraphicsEvent, GuestAccess};

use crate::constants::opcodes::*;
use crate::formats::pm4::{self, Packet};
use crate::model::{Error, Registers};
use constant_engine::{ConstantEngine, Frame};
use deferred::Deferred;
pub use renderer::{DrawsDone, Renderer};
use renderer::{finished, needs_draws_done};

/// Indirect buffers may nest this deep.
const NESTING_LIMIT: u32 = 4;

pub struct Executor {
    registers: Registers,
    index_wide: bool,
    index_base: u64,
    instances: u32,
    /// The interrupts raised since they were last taken.
    events: Vec<GraphicsEvent>,
    /// The constant RAM and the two counters; they outlive submits, frames and flips.
    constants: ConstantEngine,
    /// What the last run left when it stopped: the draw stream's buffers, innermost first
    /// (depth, words, first word not run), and the constant stream's, outermost first.
    stopped: Vec<(u32, Vec<u32>, usize)>,
    left: Vec<Frame>,
    /// End-of-pipe writes waiting for their draws; none is left once a run ends.
    deferred: std::sync::Arc<Deferred>,
}

impl Executor {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            registers: Registers::new()?,
            index_wide: false,
            index_base: 0,
            instances: 1,
            events: Vec::new(),
            constants: ConstantEngine::new(),
            stopped: Vec::new(),
            left: Vec::new(),
            deferred: Default::default(),
        })
    }

    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    /// The interrupts the executed packets raised, in order; they are handed over once.
    pub fn take_events(&mut self) -> Vec<GraphicsEvent> {
        std::mem::take(&mut self.events)
    }

    /// Executes a command buffer's packets. It has no constant buffer, so waits for one are
    /// already satisfied and the counters stay as they are.
    pub fn run(
        &mut self,
        words: &[u32],
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        self.stopped.clear();
        self.left.clear();
        let memory = self.ordered(memory, renderer)?;
        let ran = self.run_nested(words, &memory, renderer, 0);
        finished(ran, renderer, &memory)
    }

    fn run_nested(
        &mut self,
        words: &[u32],
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
        depth: u32,
    ) -> Result<(), Error> {
        let mut next = 0;
        for packet in pm4::packets(words) {
            let size = packet.as_ref().map_or(0, |(_, packet)| packet.size());
            let ran = packet.and_then(|(offset, packet)| {
                self.packet((offset, packet), memory, renderer, depth)
            });
            if let Err(error) = ran {
                // A buffer inside this one has its own entry; this one goes on after it.
                let inside = !self.stopped.is_empty();
                let at = if inside { next + size } else { next };
                self.stopped.push((depth, words.to_vec(), at));
                return Err(error);
            }
            next += size;
        }
        Ok(())
    }

    fn packet(
        &mut self,
        (offset, packet): (usize, Packet<'_>),
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
        depth: u32,
    ) -> Result<(), Error> {
        let at = |reason: String| Error::command(offset, reason);
        match packet {
            Packet::Filler => Ok(()),
            Packet::Registers { register, values } => self
                .registers
                .write(register, values)
                .ok_or_else(|| at(format!("registers from {register:#x} leave the file"))),
            Packet::Operation { opcode, body, .. } if opcode == INDIRECT_BUFFER => {
                if depth == NESTING_LIMIT {
                    return Err(at("indirect buffers nest too deep".to_owned()));
                }
                let (_, inner) = constant_packets::indirect(body, memory).map_err(at)?;
                self.run_nested(&inner, memory, renderer, depth + 1)
            }
            Packet::Operation {
                opcode,
                predicated,
                body,
                ..
            } => self
                .measured(opcode, predicated, body, memory, renderer)
                .map_err(|error| match error {
                    Error::Command { reason, .. } => at(reason),
                    other => at(other.to_string()),
                }),
        }
    }

    fn operation(
        &mut self,
        opcode: u8,
        predicated: bool,
        body: &[u32],
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        let stop = |reason: String| Error::command(0, reason);
        if let Some(why) = needs_draws_done(opcode) {
            renderer.finish(why)?;
            self.deferred.settle(memory).map_err(stop)?;
        }
        if let Some((first, values)) = pm4::register_write(opcode, body) {
            return self
                .registers
                .write(first, values)
                .ok_or_else(|| stop(format!("registers from {first:#x} leave the file")));
        }
        match opcode {
            // Fillers, markers and hints the driver leaves for itself.
            NOP => Ok(()),
            // Which register blocks a context switch loads and shadows: there is one context.
            CONTEXT_CONTROL => Ok(()),
            // Waits inside the draw engine and cache flushes: the draws run in order, with the
            // barriers they need between them, and none reads guest memory once recorded.
            ACQUIRE_MEMORY | PFP_SYNC_ME => Ok(()),
            // The constant engine may now change what the draws before the increment read:
            // each has its own copy.
            INCREMENT_DRAW_COUNTER => self.constants.draws_done(memory),
            WAIT_ON_CONSTANT_COUNTER => self.constants.catch_up(memory),
            CLEAR_STATE => self.registers.clear_context(),
            INDEX_TYPE | INDEX_BASE | INDEX_BUFFER_SIZE | NUM_INSTANCES => {
                self.index_state(opcode, body).map_err(stop)
            }
            DRAW_INDEX_2 | DRAW_INDEX_OFFSET_2 | DRAW_INDEX_AUTO => {
                let draw = self.draw(opcode, predicated, body).map_err(stop)?;
                renderer.draw(&self.registers, &draw, memory)
            }
            WRITE_DATA => memory::write_data(body, memory).map_err(stop),
            DMA_DATA => transfers::dma_data(body, &mut self.registers, memory).map_err(stop),
            EVENT_WRITE => memory::event(body).map_err(stop),
            EVENT_WRITE_END_OF_PIPE => self.end_of_pipe(body, memory, renderer),
            EVENT_WRITE_END_OF_SHADER => memory::end_of_shader(body, memory).map_err(stop),
            WAIT_REGISTER_OR_MEMORY => memory::wait(body, &self.registers, memory).map_err(stop),
            other => {
                let name = pm4::opcode_name(other).unwrap_or("an unknown operation");
                Err(stop(format!("{name} ({other:#04x}) is not executed yet")))
            }
        }
    }
}
