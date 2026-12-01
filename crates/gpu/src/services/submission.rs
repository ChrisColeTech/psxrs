//! Submitted command buffers: read from guest memory and run through the executor.

use os::{CommandBuffer, GraphicsEvent, GuestAccess};

use super::executor::Renderer;
use super::host::Host;
use crate::constants::opcodes::NOP;
use crate::formats::pm4::{self, Packet};
use crate::model::{Draw, Error, Registers, draw_state};

/// Until the device renderer lands, a draw stops the run and says what it needed.
struct Describing;

impl Renderer for Describing {
    fn draw(
        &mut self,
        registers: &Registers,
        draw: &Draw,
        _: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let needed = draw_state::describe(registers, draw);
        Err(Error::Unsupported(format!("drawing ({needed})")))
    }
}

fn read(buffer: &CommandBuffer, memory: &dyn GuestAccess) -> Result<Vec<u32>, Error> {
    let mut bytes = vec![0u8; buffer.bytes as usize];
    memory
        .read(buffer.address, &mut bytes)
        .map_err(|error| Error::Guest(error.to_string()))?;
    pm4::words(&bytes)
}

/// A constant command buffer that holds anything but fillers is not executed yet.
fn check_constants(words: &[u32]) -> Result<(), Error> {
    for packet in pm4::packets(words) {
        let (offset, packet) = packet?;
        if let Packet::Operation { opcode, .. } = packet
            && opcode != NOP
        {
            let name = pm4::opcode_name(opcode).unwrap_or("an unknown operation");
            let reason = format!("{name} ({opcode:#04x}) in a constant command buffer");
            return Err(Error::command(offset, reason));
        }
    }
    Ok(())
}

impl Host {
    pub(super) fn run_buffers(
        &self,
        buffers: &[(CommandBuffer, CommandBuffer)],
        memory: &dyn GuestAccess,
    ) -> Result<Vec<GraphicsEvent>, Error> {
        let mut executor = self.executor()?;
        for (index, (draw, constant)) in buffers.iter().enumerate() {
            let named = |error: Error| {
                let address = draw.address;
                Error::Submitted(format!(
                    "draw command buffer {index} at {address:#x}: {error}"
                ))
            };
            check_constants(&read(constant, memory)?).map_err(named)?;
            let words = read(draw, memory)?;
            executor
                .run(&words, memory, &mut Describing)
                .map_err(named)?;
        }
        Ok(executor.take_events())
    }

    pub(super) fn run_words(&self, words: &[u32], memory: &dyn GuestAccess) -> Result<(), Error> {
        self.executor()?.run(words, memory, &mut Describing)
    }
}
