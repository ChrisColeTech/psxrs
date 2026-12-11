//! The packets whose write of guest memory the device can make in order with the dispatches
//! before it (`QueuedWrite`, `platform/wave_batch.rs`), as the command processor makes it on
//! the console once the shaders before it end.

use super::super::renderer::{GdsWrite, QueuedWrite};
use super::words;
use crate::constants::opcodes::{DMA_DATA, EVENT_WRITE_END_OF_SHADER};

/// `CS_DONE`, the event of an end-of-shader write after compute shaders only.
const CS_DONE: u32 = 0x2f;
/// A DMA source or destination in memory: 0, or 3 (through the L2 cache).
const MEMORY: [u32; 2] = [0, 3];
/// A DMA source or destination in the Global Data Share, and the packet's own word as the
/// source (`transfers.rs`).
const GDS: u32 = 1;
const PACKET_WORD: u32 = 2;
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
            let selects = (control >> 29 & 3, control >> 20 & 3);
            let bytes = u64::from(command & 0x1f_ffff);
            if command & FLAGS != 0 || bytes == 0 {
                return None;
            }
            let source = u64::from(source_low) | u64::from(source_high) << 32;
            let target = u64::from(target_low) | u64::from(target_high) << 32;
            let memory = |select: u32| MEMORY.contains(&select);
            // A GDS range that leaves its 64 KiB is the executor's to name (`transfers.rs`).
            let inside = |offset: u32| u64::from(offset) + bytes <= crate::constants::GDS_BYTES;
            let (from, to) = (u64::from(source_low), u64::from(target_low));
            let gds = match selects {
                (one, other) if memory(one) && memory(other) => {
                    return Some(QueuedWrite::Copy {
                        source,
                        target,
                        bytes,
                    });
                }
                (GDS, select) if memory(select) && inside(source_low) => GdsWrite::Out {
                    offset: from,
                    target,
                    bytes,
                },
                (PACKET_WORD, GDS) if inside(target_low) => GdsWrite::Fill {
                    offset: to,
                    word: source_low,
                    bytes,
                },
                (select, GDS) if memory(select) && inside(target_low) => GdsWrite::In {
                    source,
                    offset: to,
                    bytes,
                },
                _ => return None,
            };
            Some(QueuedWrite::Gds(gds))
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
            Self::Gds(GdsWrite::Fill { .. }) => Vec::new(),
            Self::Gds(GdsWrite::In { source, bytes, .. }) => vec![(source, bytes)],
            Self::Gds(GdsWrite::Out { target, bytes, .. }) => vec![(target, bytes)],
        }
    }

    /// Whether it writes guest memory: a draw that reads that memory as it runs goes first.
    pub fn writes_guest(&self) -> bool {
        !matches!(self, Self::Gds(GdsWrite::Fill { .. } | GdsWrite::In { .. }))
    }
}
