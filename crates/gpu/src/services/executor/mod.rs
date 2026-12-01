//! The PM4 executor: walks a command buffer's packets in order, keeps the register file and
//! the index state, hands each draw to a `Renderer`, and does the stream's CPU-visible work
//! itself (memory writes, fences, waits). A packet it does not execute stops the run with the
//! packet's name and word offset; nothing is skipped silently.
//! reference-matched: shadPS4Plus `video_core/amdgpu/liverpool.cpp:230-800` (what each packet
//! does), `pm4_cmds.h` (the packet layouts cited beside each handler).

mod draws;
mod memory;
mod transfers;

use os::{GraphicsEvent, GuestAccess};

use crate::constants::opcodes::*;
use crate::formats::pm4::{self, Packet};
use crate::model::{Draw, Error, Registers};

/// What turns a draw into pixels.
pub trait Renderer {
    /// Executes one draw with the registers as they stand.
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error>;
}

/// Indirect buffers may nest this deep.
const NESTING_LIMIT: u32 = 4;

pub struct Executor {
    registers: Registers,
    index_wide: bool,
    index_base: u64,
    instances: u32,
    /// The interrupts raised since they were last taken.
    events: Vec<GraphicsEvent>,
}

impl Executor {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            registers: Registers::new()?,
            index_wide: false,
            index_base: 0,
            instances: 1,
            events: Vec::new(),
        })
    }

    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    /// The interrupts the executed packets raised, in order; they are handed over once.
    pub fn take_events(&mut self) -> Vec<GraphicsEvent> {
        std::mem::take(&mut self.events)
    }

    /// Executes a command buffer's packets.
    pub fn run(
        &mut self,
        words: &[u32],
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        self.run_nested(words, memory, renderer, 0)
    }

    fn run_nested(
        &mut self,
        words: &[u32],
        memory: &dyn GuestAccess,
        renderer: &mut dyn Renderer,
        depth: u32,
    ) -> Result<(), Error> {
        for packet in pm4::packets(words) {
            let (offset, packet) = packet?;
            let at = |reason: String| Error::command(offset, reason);
            match packet {
                Packet::Filler => {}
                Packet::Registers { register, values } => self
                    .registers
                    .write(register, values)
                    .ok_or_else(|| at(format!("registers from {register:#x} leave the file")))?,
                Packet::Operation { opcode, body, .. } if opcode == INDIRECT_BUFFER => {
                    if depth == NESTING_LIMIT {
                        return Err(at("indirect buffers nest too deep".to_owned()));
                    }
                    let inner = memory::indirect(body, memory).map_err(at)?;
                    self.run_nested(&inner, memory, renderer, depth + 1)?;
                }
                Packet::Operation {
                    opcode,
                    predicated,
                    body,
                    ..
                } => self
                    .operation(opcode, predicated, body, memory, renderer)
                    .map_err(|error| match error {
                        Error::Command { reason, .. } => at(reason),
                        other => at(other.to_string()),
                    })?,
            }
        }
        Ok(())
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
            // Waits between the GPU's engines and cache flushes: packets run here in order,
            // one at a time, so each is already satisfied when it is reached.
            ACQUIRE_MEMORY | PFP_SYNC_ME | INCREMENT_DRAW_COUNTER | WAIT_ON_CONSTANT_COUNTER => {
                Ok(())
            }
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
            EVENT_WRITE_END_OF_PIPE => {
                if memory::end_of_pipe(body, memory).map_err(stop)? {
                    let ident = END_OF_PIPE_EVENT;
                    self.events.push(GraphicsEvent::EndOfPipe { ident });
                }
                Ok(())
            }
            EVENT_WRITE_END_OF_SHADER => memory::end_of_shader(body, memory).map_err(stop),
            WAIT_REGISTER_OR_MEMORY => memory::wait(body, &self.registers, memory).map_err(stop),
            other => {
                let name = pm4::opcode_name(other).unwrap_or("an unknown operation");
                Err(stop(format!("{name} ({other:#04x}) is not executed yet")))
            }
        }
    }
}
