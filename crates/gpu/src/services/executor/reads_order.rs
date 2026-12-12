//! Which packets wait until every draw handed off has read its guest memory
//! (`Renderer::reads_done`, `docs/waves/FLWIN-BIND.md`): a renderer may read a draw's memory on
//! a thread of its own while the packets after the draw run. Every packet waits but those that
//! only set state, read guest memory or draw; a packet that may write guest memory waits only
//! when it writes some.

use super::written::written;
use crate::constants::opcodes::*;

/// Whether the packet waits for the draws' reads before it runs. Register writes, which only
/// set state, are not asked about.
pub(super) fn waits_for_reads(opcode: u8, body: &[u32]) -> bool {
    match opcode {
        NOP | CONTEXT_CONTROL | ACQUIRE_MEMORY | PFP_SYNC_ME | CLEAR_STATE | SET_BASE => false,
        INDEX_TYPE | INDEX_BASE | INDEX_BUFFER_SIZE | NUM_INSTANCES => false,
        DRAW_INDEX_2 | DRAW_INDEX_OFFSET_2 | DRAW_INDEX_AUTO => false,
        DRAW_INDIRECT | DRAW_INDEX_INDIRECT => false,
        // Only an occlusion dump writes; other events don't touch memory.
        EVENT_WRITE => written(opcode, body).is_some(),
        // A transfer into registers or the GDS writes no guest memory (the GDS waits itself).
        WRITE_DATA | DMA_DATA | RELEASE_MEMORY => {
            written(opcode, body).is_none_or(|(_, count)| count > 0)
        }
        _ => true,
    }
}

/// Whether the packet reads and writes no guest memory on the command thread, so it may go
/// behind a dispatch made later (`Renderer::dispatches_before_draw`, ISSREF item 8b): a
/// direct draw, a packet that only sets state, an event that writes nothing.
pub(super) fn behind_dispatches(opcode: u8, body: &[u32]) -> bool {
    match opcode {
        DRAW_INDEX_2 | DRAW_INDEX_OFFSET_2 | DRAW_INDEX_AUTO => true,
        INDEX_TYPE | INDEX_BASE | INDEX_BUFFER_SIZE | NUM_INSTANCES => true,
        CONTEXT_CONTROL | PFP_SYNC_ME | CLEAR_STATE | SET_BASE => true,
        EVENT_WRITE => written(opcode, body).is_none(),
        _ => false,
    }
}

/// What the wait is counted under (`measured/bind_drains.rs`).
pub(super) fn why(opcode: u8) -> &'static str {
    match opcode {
        DISPATCH_DIRECT => "a dispatch",
        WRITE_DATA => "a data write",
        DMA_DATA => "a DMA write",
        EVENT_WRITE | RELEASE_MEMORY => "an event's write",
        EVENT_WRITE_END_OF_PIPE | EVENT_WRITE_END_OF_SHADER => "a label",
        WAIT_REGISTER_OR_MEMORY => "a wait",
        _ => "another packet",
    }
}

#[cfg(test)]
#[path = "tests/behind_dispatches.rs"]
mod behind_tests;
#[cfg(test)]
#[path = "tests/reads_order.rs"]
mod tests;
