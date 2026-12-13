//! The PM4 executor: walks a command buffer's packets in order, keeps the register file and
//! the index state, hands each draw to a `Renderer`, and does the stream's CPU-visible work
//! itself (memory writes, fences, waits). A packet it does not execute stops the run with the
//! packet's name and word offset; nothing is skipped silently.
//! reference-matched: shadPS4Plus `video_core/amdgpu/liverpool.cpp:230-800` (what each packet
//! does), `pm4_cmds.h` (the packet layouts cited beside each handler).

mod constant_engine;
mod constant_packets;
mod deferred;
mod dispatch;
mod draws;
mod lander;
mod memory;
mod operation;
mod pair;
mod reads_order;
mod remaining;
mod renderer;
mod submission;
mod transfers;
mod wait_order;
mod written;

pub use wait_order::wait_line;

use os::{GraphicsEvent, GuestAccess};

use crate::constants::opcodes::*;
use crate::formats::pm4::{self, Packet};
use crate::model::{Error, Registers};
use constant_engine::{ConstantEngine, Frame};
use deferred::Ordered;
pub use renderer::{DeviceWrites, GdsWrite, QueuedWrite, Renderer};
use renderer::{finished, needs_draws_done};
pub use submission::Submission;

/// Indirect buffers may nest this deep.
const NESTING_LIMIT: u32 = 4;

pub struct Executor {
    registers: Registers,
    index_wide: bool,
    index_base: u64,
    instances: u32,
    /// Where `SET_BASE` put the indirect draws' arguments.
    indirect_base: u64,
    /// The GDS: zeroed once and kept across submits, frames and flips.
    gds: Vec<u8>,
    /// The interrupts raised since they were last taken.
    events: Vec<GraphicsEvent>,
    /// The constant RAM and the two counters; they outlive submits, frames and flips.
    constants: ConstantEngine,
    /// What the last run left when it stopped: the draw stream's buffers, innermost first
    /// (depth, words, first word not run), and the constant stream's, outermost first.
    stopped: Vec<(u32, Vec<u32>, usize)>,
    left: Vec<Frame>,
    /// The occlusion count the next pixel-pipe dump writes (`memory::event`).
    occlusion: u64,
    /// The put-off writes the runs left (`deferred_carry.rs`), and the thread that lands them
    /// as their batches end, once there is one (`lander.rs`).
    pending: deferred::Pending,
    lander: Option<lander::Lander>,
    /// The renderer's device work in flight, which the host's reads and the landing of the
    /// put-off writes wait for (W3); kept from the last run for `land`.
    device: Option<std::sync::Arc<dyn DeviceWrites>>,
    /// More buffers of the submission follow the one running (`run_one`).
    more: bool,
}

impl Executor {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            registers: Registers::new()?,
            index_wide: false,
            index_base: 0,
            instances: 1,
            indirect_base: 0,
            gds: vec![0u8; crate::constants::GDS_BYTES as usize],
            events: Vec::new(),
            constants: ConstantEngine::new(),
            stopped: Vec::new(),
            left: Vec::new(),
            occlusion: 0,
            pending: deferred::Pending::default(),
            lander: None,
            device: None,
            more: false,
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
        let submission = self.begin_submission(memory, renderer);
        let ran = self.run_ordered(words, &submission.0, renderer);
        self.end_submission(submission, renderer, ran)
    }

    fn run_ordered(
        &mut self,
        words: &[u32],
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
    ) -> Result<(), Error> {
        self.stopped.clear();
        self.left.clear();
        let ran = self.run_nested(words, memory, renderer, 0);
        let ran = self.last_reads(ran, renderer);
        finished(ran, renderer, memory, self.more)
    }

    fn run_nested(
        &mut self,
        words: &[u32],
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
        depth: u32,
    ) -> Result<(), Error> {
        let mut next = 0;
        for packet in pm4::packets(words) {
            let size = packet.as_ref().map_or(0, |(_, packet)| packet.size());
            let ran = packet.and_then(|(offset, packet)| {
                self.packet((offset, words[offset], packet), memory, renderer, depth)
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
        (offset, header, packet): (usize, u32, Packet<'_>),
        memory: &Ordered<'_>,
        renderer: &mut dyn Renderer,
        depth: u32,
    ) -> Result<(), Error> {
        let at = |reason: String| Error::command(offset, reason);
        match packet {
            Packet::Filler => Ok(()),
            Packet::Operation { opcode, body, .. } if opcode == INDIRECT_BUFFER => {
                if depth == NESTING_LIMIT {
                    return Err(at("indirect buffers nest too deep".to_owned()));
                }
                // Its words are read from guest memory a dispatch put off may write.
                renderer.dispatches_done()?;
                let (_, inner) = constant_packets::indirect(body, memory).map_err(at)?;
                self.run_nested(&inner, memory, renderer, depth + 1)
            }
            Packet::Operation {
                opcode,
                predicated,
                body,
                ..
            } => self
                .measured((opcode, header), predicated, body, memory, renderer)
                .map_err(|error| match error {
                    Error::Command { reason, .. } => at(reason),
                    other => at(other.to_string()),
                }),
        }
    }
}
