//! The gfx10 draws and dispatches beyond `DRAW_INDEX_AUTO` and `DRAW_INDEX_OFFSET_2`, and what
//! they read: the index count and the indirect arguments' base.
//!
//! - `INDEX_BUFFER_SIZE` (2 words): the count.
//! - `DRAW_INDEX_2` (6 words): the most indices, the address (even), the count (at most the
//!   most), the initiator (0 or bit 5).
//! - `SET_BASE` (4 words): header bit 1 chooses dispatches over draws; then 1, the address
//!   (8-byte aligned) and its high half.
//! - `DRAW_INDIRECT` / `DRAW_INDEX_INDIRECT` (5 words): the offset, the registers (two words),
//!   the initiator (2 or 0, with bit 5).
//! - `DISPATCH_DIRECT` (5 words) and `DISPATCH_INDIRECT` (3 words with an offset, 4 with an
//!   address): the initiator has only the bits the library writes (`0xa079`), with bit 0 set.
//!
//! reference-matched: rps5e `agc/builders.rs:36-92` and its builders of these packets.

use super::wide;
use crate::constants::gfx10::*;
use crate::model::gfx10::Command;

const DISPATCH_BITS: u32 = 0xa079;

/// The packet, or `None` when the opcode is not one of these.
pub(super) fn command(
    opcode: u32,
    flags: u32,
    body: &[u32],
) -> Option<Result<Command<'_>, String>> {
    let odd = || {
        Err(format!(
            "opcode {opcode:#04x} with words {body:x?} and flags {flags:#x}"
        ))
    };
    let known = match (opcode, flags, body) {
        (SET_BASE, 0 | 2, &[1, low, high]) if low & 7 == 0 => Command::IndirectBase {
            dispatch: flags == 2,
            address: wide(low, high),
        },
        (SET_BASE, ..) => return Some(odd()),
        (_, 1.., _) => return None,
        (INDEX_BUFFER_SIZE, _, &[count]) => Command::IndexCount(count),
        (DRAW_INDEX_2, _, &[most, low, high, count, initiator])
            if low & 1 == 0 && count <= most && initiator & !0x20 == 0 =>
        {
            let address = wide(low, high);
            Command::DrawListed {
                address,
                count,
                initiator,
            }
        }
        (DRAW_INDIRECT | DRAW_INDEX_INDIRECT, _, &[offset, low, high, initiator]) => {
            let indexed = opcode == DRAW_INDEX_INDIRECT;
            if initiator & !0x20 != if indexed { 0 } else { 2 } {
                return Some(odd());
            }
            let registers = wide(low, high);
            Command::DrawIndirect {
                indexed,
                offset,
                registers,
                initiator,
            }
        }
        (DISPATCH_DIRECT, _, &[x, y, z, initiator]) if dispatching(initiator) => {
            Command::Dispatch {
                groups: [x, y, z],
                initiator,
            }
        }
        (DISPATCH_INDIRECT, _, &[offset, initiator]) if dispatching(initiator) => {
            let at = u64::from(offset);
            Command::DispatchIndirect {
                at,
                from_base: true,
                initiator,
            }
        }
        (DISPATCH_INDIRECT, _, &[low, high, initiator]) if dispatching(initiator) => {
            let at = wide(low, high);
            Command::DispatchIndirect {
                at,
                from_base: false,
                initiator,
            }
        }
        (INDEX_BUFFER_SIZE | DRAW_INDEX_2 | DRAW_INDIRECT | DRAW_INDEX_INDIRECT, ..)
        | (DISPATCH_DIRECT | DISPATCH_INDIRECT, ..) => return Some(odd()),
        _ => return None,
    };
    Some(Ok(known))
}

fn dispatching(initiator: u32) -> bool {
    initiator & 1 != 0 && initiator & !DISPATCH_BITS == 0
}
