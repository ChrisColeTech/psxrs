//! Draws and dispatches beyond the direct ones in `draws`: an indexed draw with its own index
//! address, draws and dispatches whose arguments are in memory, the base those arguments are
//! read from, and the index count.
//!
//! - `SetIndexCount` (`INDEX_BUFFER_SIZE`, 2 words): the count, 0 written as 1.
//! - `DrawIndex` (`DRAW_INDEX_2`, 6 words): the most indices, the address, the count, the
//!   initiator. A null or odd address writes nothing and answers 0.
//! - `DrawIndirect` / `DrawIndexIndirect` (5 words): the arguments' offset from the base, the
//!   registers the hardware writes the base vertex, the draw index and the first instance to
//!   (`0x280` when the modifier does not ask for one), the initiator.
//! - `SetBaseIndirectArgs` (`SET_BASE`, 4 words): the header's bit 1 is the kind (0 draws, 1
//!   dispatches), then 1, the address (8-byte aligned) and its high half.
//! - `CbDispatch` (`DISPATCH_DIRECT`, 5 words) and `DispatchIndirect` (3 words with an offset
//!   from the base on the graphics queue, 4 with an address on a compute queue): the
//!   initiator keeps the modifier's bits `0xa038` and sets `0x41`.
//!
//! reference-matched: rps5e `agc/builders.rs:36-92` (the initiators and register locations)
//! and the builders it registers for these NIDs.

use super::packets::{header, high, low, packet};
use super::{Row, value};
use crate::{Args, RegistryError};

const SET_BASE: u32 = 0x11;
const INDEX_BUFFER_SIZE: u32 = 0x13;
const DISPATCH_DIRECT: u32 = 0x15;
const DISPATCH_INDIRECT: u32 = 0x16;
const DRAW_INDIRECT: u32 = 0x24;
const DRAW_INDEX_INDIRECT: u32 = 0x25;
const DRAW_INDEX_2: u32 = 0x27;
/// A register location the modifier did not ask for.
const NO_REGISTER: u64 = 0x280;

pub(super) const FUNCTIONS: [Row; 8] = [
    ("8N2tmT3jmC8", "sceAgcDcbSetIndexCount", 2, |args| {
        let count = low(value(args, 1)).max(1);
        packet(args, &[header(INDEX_BUFFER_SIZE, 2, 0), count])
    }),
    ("q88lQ+GP5Yk", "sceAgcDcbDrawIndex", 4, draw_index),
    ("1q1titRBL6o", "sceAgcDcbDrawIndirect", 3, |args| {
        let modifier = value(args, 2);
        let initiator = draw_initiator(modifier) | 2;
        draw_indirect(args, DRAW_INDIRECT, locations(modifier, false), initiator)
    }),
    ("t1vNu082-jM", "sceAgcDcbDrawIndexIndirect", 3, |args| {
        let modifier = value(args, 2);
        let first_index = (modifier & 2) << 59;
        let at = locations(modifier, true) | first_index;
        draw_indirect(args, DRAW_INDEX_INDIRECT, at, draw_initiator(modifier))
    }),
    ("RmaJwLtc8rY", "sceAgcDcbSetBaseIndirectArgs", 3, |args| {
        let (kind, address) = (low(value(args, 1)) & 1, value(args, 2));
        let first = header(SET_BASE, 4, kind << 1);
        packet(args, &[first, 1, low(address) & !7, high(address)])
    }),
    ("k3GhuSNmBLU", "sceAgcCbDispatch", 5, |args| {
        let size = [1, 2, 3].map(|index| low(value(args, index)));
        let initiator = dispatch_initiator(value(args, 4));
        let first = header(DISPATCH_DIRECT, 5, 0);
        packet(args, &[first, size[0], size[1], size[2], initiator])
    }),
    ("CtB+A9-VxO0", "sceAgcDcbDispatchIndirect", 3, |args| {
        let initiator = dispatch_initiator(value(args, 2));
        let first = header(DISPATCH_INDIRECT, 3, 0);
        packet(args, &[first, low(value(args, 1)), initiator])
    }),
    ("j3EtxFkSIhQ", "sceAgcAcbDispatchIndirect", 3, |args| {
        let (address, initiator) = (value(args, 1), dispatch_initiator(value(args, 2)));
        let first = header(DISPATCH_INDIRECT, 4, 0);
        packet(args, &[first, low(address), high(address), initiator])
    }),
];

/// An indexed draw's initiator: 0, or bit 5 from the modifier's bit 8 unless bit 32 is set.
fn draw_initiator(modifier: u64) -> u32 {
    match modifier & 1 << 32 {
        0 => low(modifier) >> 3 & 0x20,
        _ => 0,
    }
}

fn dispatch_initiator(modifier: u64) -> u32 {
    low(modifier) & 0xa038 | 0x41
}

/// The first register of the stage's user data the modifier counts from: bits 29-31.
fn user_data(modifier: u32) -> u64 {
    match modifier >> 29 {
        3 | 5 => 0x10c,
        _ => 0x8c,
    }
}

/// The base vertex's register (bits 0-15), the draw index's (16-31, indexed draws only) and the
/// first instance's (32-47).
fn locations(modifier: u64, indexed: bool) -> u64 {
    let (modifier, base) = (low(modifier), user_data(low(modifier)));
    let field = |enabled: u32, shift: u32| match modifier & enabled {
        0 => NO_REGISTER,
        _ => base + u64::from(modifier >> shift & 0x1f),
    };
    let mut at = field(1, 9) | field(4, 19) << 32;
    if indexed && modifier & 2 != 0 {
        at |= field(2, 14) << 16;
    }
    at
}

/// `(buffer, offset, modifier)`.
fn draw_indirect(
    args: &dyn Args,
    opcode: u32,
    at: u64,
    initiator: u32,
) -> Result<u64, RegistryError> {
    let offset = low(value(args, 1));
    let words = [header(opcode, 5, 0), offset, low(at), high(at), initiator];
    packet(args, &words)
}

/// `(buffer, count, indices, modifier)`.
fn draw_index(args: &dyn Args) -> Result<u64, RegistryError> {
    let (count, address, modifier) = (low(value(args, 1)), value(args, 2), value(args, 3));
    if address == 0 || address & 1 != 0 {
        return Ok(0);
    }
    let initiator = draw_initiator(modifier);
    let words = [
        header(DRAW_INDEX_2, 6, 0),
        count.max(1),
        low(address),
        high(address),
        count,
        initiator,
    ];
    packet(args, &words)
}
