//! The packets whose write of guest memory the device can make in order with the dispatches
//! before it (`QueuedWrite`, `platform/wave_batch.rs`), as the command processor makes it on
//! the console once the shaders before it end.

use super::super::renderer::QueuedWrite;
use super::words;
use crate::constants::opcodes::{DMA_DATA, EVENT_WRITE_END_OF_SHADER};

/// `CS_DONE`, the event of an end-of-shader write after compute shaders only.
const CS_DONE: u32 = 0x2f;
/// A DMA source or destination in memory: 0, or 3 (through the L2 cache).
const MEMORY: [u32; 2] = [0, 3];
/// The DMA count's flags: a register source or destination, a source or destination that
/// doesn't advance (`transfers.rs`).
const FLAGS: u32 = 0xf << 26;

/// The packet's write, when it is one the device can make.
/// reference-matched: shadPS4 `pm4_cmds.h:768-808` (an end-of-shader write: event type, address,
/// command 2 the fence's data word), `liverpool.cpp:728-736` (it signals the fence), and
/// `liverpool.cpp:784-790` (a DMA from memory to memory is a copy of its byte count).
pub fn queued_write(opcode: u8, body: &[u32]) -> Option<QueuedWrite> {
    match opcode {
        EVENT_WRITE_END_OF_SHADER => {
            let [event, low, control, value] = words(body).ok()?;
            let address = u64::from(low) | u64::from(control & 0xffff) << 32;
            let fence = event & 0x3f == CS_DONE && control >> 29 == 2 && low & 3 == 0;
            fence.then_some(QueuedWrite::Word { address, value })
        }
        DMA_DATA => {
            let [
                control,
                source_low,
                source_high,
                target_low,
                target_high,
                command,
            ] = words(body).ok()?;
            let (source, target) = (control >> 29 & 3, control >> 20 & 3);
            let bytes = u64::from(command & 0x1f_ffff);
            let copy = MEMORY.contains(&source) && MEMORY.contains(&target);
            let source = u64::from(source_low) | u64::from(source_high) << 32;
            let target = u64::from(target_low) | u64::from(target_high) << 32;
            (copy && command & FLAGS == 0 && bytes > 0).then_some(QueuedWrite::Copy {
                source,
                target,
                bytes,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "tests/memory_queued.rs"]
mod tests;

impl QueuedWrite {
    /// The guest bytes it reads or writes.
    pub fn ranges(&self) -> Vec<(u64, u64)> {
        match *self {
            Self::Word { address, .. } => vec![(address, 4)],
            Self::Copy {
                source,
                target,
                bytes,
            } => vec![(source, bytes), (target, bytes)],
        }
    }
}
