//! Command-processor flow: stalling the parser until the engine catches up, and turning a packet
//! already written into a `NOP` of the same length.
//!
//! - `sceAgcDcbStallCommandBufferParser(buffer)`: `PFP_SYNC_ME`, two words, the data 0.
//! - `sceAgcSetNop(packet)`: the header keeps its type and count and gets the `NOP` opcode with
//!   no flags; a marker (`0x6875` in the first data word's high half) loses its signature, so
//!   it isn't read as one. A null packet is the invalid-argument error.
//!
//! reference-matched: rps5e `agc/builders.rs:191-193`, `agc/patch.rs:125-145`.

use super::object::word;
use super::packets::{NOP, header, packet};
use super::{INVALID_ARGUMENT, Row, value};
use crate::gnm_packets::write;
use crate::{Args, RegistryError};

const PFP_SYNC_ME: u32 = 0x42;
const KEPT: u32 = 0xffff_0003;
const MARKER: u32 = 0x6875_0000;

pub(super) const FUNCTIONS: [Row; 2] = [
    (
        "u2T2DiA5hRI",
        "sceAgcDcbStallCommandBufferParser",
        1,
        |args| packet(args, &[header(PFP_SYNC_ME, 2, 0), 0]),
    ),
    ("K2mciNVxUCE", "sceAgcSetNop", 1, set_nop),
];

fn set_nop(args: &dyn Args) -> Result<u64, RegistryError> {
    let at = value(args, 0);
    if at == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let first = word(args, at)?;
    write(args, at, &[first & KEPT | NOP << 8])?;
    // A type-3 packet has data unless its count is all ones (a one-word NOP).
    let has_data = first >> 30 == 3 && first >> 16 & 0x3fff != 0x3fff;
    if has_data {
        let data = word(args, at + 4)?;
        if data & 0xffff_0000 == MARKER {
            write(args, at + 4, &[data & 0xffff])?;
        }
    }
    Ok(0)
}
