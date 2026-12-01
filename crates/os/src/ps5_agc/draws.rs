//! Draws, the index and instance state they use, and the packets around a frame: queue reset,
//! context state, the wait before rendering and the flip.
//!
//! **The wait, the flip and the context operation are `NOP`s with a subtype in header bits
//! 2-7**, which hardware would skip: the driver gives them their meaning.
//!
//! reference-matched, the same words in both unless noted: rps5e `agc/builders.rs`, AnyPS5
//! `DcbDraw/src`, `DcbFlow/src/Control.cpp`, `DcbState/src/{ContextState,Display}.cpp`,
//! `Execution/include/VideoOutput.hpp:16-20`.
//! - The wait before rendering is 4 words: AnyPS5, and rps5e's own driver calls
//!   (`agc/driver.rs:654,679`). rps5e's builder writes 7 (`builders.rs:1004-1008`).
//! - A field one masks and the other refuses stops by name: queue reset's state over 15 or
//!   operation over 12 bits, an odd index address, and index size 3.

use super::packets::{NOP, emit, header, high, low, packet, reserve};
use super::{Row, refuse, value};
use crate::{Args, RegistryError};

const CLEAR_STATE: u32 = 0x12;
const INDEX_BASE: u32 = 0x26;
const DRAW_INDEX_AUTO: u32 = 0x2d;
const NUM_INSTANCES: u32 = 0x2f;
const DRAW_INDEX_OFFSET: u32 = 0x35;
const SET_UCONFIG_INDEX: u32 = 0x7a;
/// The index type register, with the packet's index field set to 2.
const INDEX_TYPE: u32 = 0x2000_0243;

/// A `NOP` header's low byte for each subtype.
pub(super) const WAIT_RENDERING: u32 = 0x06 << 2;
pub(super) const FLIP: u32 = 0x17 << 2;
pub(super) const CONTEXT_STATE: u32 = 0x1a << 2;

pub(super) const FUNCTIONS: [Row; 9] = [
    ("TRO721eVt4g", "sceAgcDcbResetQueue", 3, reset_queue),
    (
        "qj7QZpgr9Uw",
        "sceAgcDcbContextStateOp_0100",
        2,
        context_state,
    ),
    (
        "MWiElSNE8j8",
        "sceAgcDcbWaitUntilSafeForRendering",
        3,
        |args| {
            let (port, buffer) = (low(value(args, 1)), low(value(args, 2)));
            packet(args, &[header(NOP, 4, WAIT_RENDERING), port, buffer, 0])
        },
    ),
    ("YUeqkyT7mEQ", "sceAgcDcbSetFlip", 5, |args| {
        let [port, buffer, mode] = [1, 2, 3].map(|index| low(value(args, index)));
        let flip = value(args, 4);
        let first = header(NOP, 6, FLIP);
        packet(args, &[first, port, buffer, mode, low(flip), high(flip)])
    }),
    ("l4fM9K-Lyks", "sceAgcDcbSetIndexBuffer", 2, |args| {
        let indices = value(args, 1);
        if indices & 1 != 0 {
            let detail = format!("indices at {indices:#x}");
            return Err(refuse("sceAgcDcbSetIndexBuffer", detail));
        }
        let first = header(INDEX_BASE, 3, 0);
        packet(args, &[first, low(indices), high(indices)])
    }),
    ("-KRzWekV120", "sceAgcDcbSetIndexSize_0600", 4, index_size),
    ("tSBxhAPyytQ", "sceAgcDcbSetNumInstances", 2, |args| {
        packet(args, &[header(NUM_INSTANCES, 2, 0), low(value(args, 1))])
    }),
    ("Yw0jKSqop+E", "sceAgcDcbDrawIndexAuto", 3, |args| {
        let initiator = initiator(value(args, 2)) | 2;
        let first = header(DRAW_INDEX_AUTO, 3, 0);
        packet(args, &[first, low(value(args, 1)), initiator])
    }),
    ("B+aG9DUnTKA", "sceAgcDcbDrawIndexOffset", 4, |args| {
        let (offset, count) = (low(value(args, 1)), low(value(args, 2)));
        let initiator = initiator(value(args, 3));
        let first = header(DRAW_INDEX_OFFSET, 5, 0);
        packet(args, &[first, count.max(1), offset, count, initiator])
    }),
];

/// The draw initiator bit a modifier asks for; bit 32 of the modifier turns it off.
fn initiator(modifier: u64) -> u32 {
    match modifier & 1 << 32 {
        0 => low(modifier) >> 3 & 0x20,
        _ => 0,
    }
}

/// `(buffer, operation, state)`.
fn reset_queue(args: &dyn Args) -> Result<u64, RegistryError> {
    let (operation, state) = (low(value(args, 1)), low(value(args, 2)));
    if operation > 0xfff || state > 0xf {
        let detail = format!("operation {operation:#x}, state {state:#x}");
        return Err(refuse("sceAgcDcbResetQueue", detail));
    }
    packet(args, &[header(CLEAR_STATE, 2, 0), state])
}

/// `(buffer, size, cache policy, per-instance object id)`; size 0 is 16 bits, 1 is 32, 2 is 8.
fn index_size(args: &dyn Args) -> Result<u64, RegistryError> {
    let [size, cache, object] = [1, 2, 3].map(|index| low(value(args, index)) & 0xff);
    if size > 2 || object > 1 {
        let detail = format!("index size {size}, object id {object}");
        return Err(refuse("sceAgcDcbSetIndexSize_0600", detail));
    }
    let setting = 0x400 | size | (cache & 3) << 6 | object << 14;
    packet(
        args,
        &[header(SET_UCONFIG_INDEX, 3, 0), INDEX_TYPE, setting],
    )
}

/// `(buffer, operation)`: 0 clears the context state, 1 pushes it, 2 pops it and 3 pushes and
/// clears it. The first packet says which. The rest are plain `NOP`s that fill the sizes the
/// library's own packets have. The 22 words of the saved or restored state stay together.
fn context_state(args: &dyn Args) -> Result<u64, RegistryError> {
    let (buffer, operation) = (value(args, 0), low(value(args, 1)));
    let (before, after): (&[u32], &[u32]) = match operation {
        0 => (&[5], &[]),
        1 => (&[], &[3, 2]),
        2 => (&[3], &[2]),
        3 => (&[], &[3, 2, 5]),
        other => {
            let detail = format!("operation {other}");
            return Err(refuse("sceAgcDcbContextStateOp_0100", detail));
        }
    };
    let mut first = 0;
    let mut add = |sizes: &[u32]| -> Result<bool, RegistryError> {
        for &size in sizes {
            let mut words = vec![0; size as usize];
            words[0] = header(NOP, size, 0);
            if first == 0 {
                words[0] = header(NOP, size, CONTEXT_STATE);
                words[1] = operation;
            }
            let at = emit(args, buffer, &words)?;
            if at == 0 {
                return Ok(false);
            }
            if first == 0 {
                first = at;
            }
        }
        Ok(true)
    };
    let mut fits = add(before)?;
    if operation != 0 {
        fits = fits && reserve(args, buffer, 22)?.is_some() && add(&[5, 8, 9])?;
        fits = fits && add(after)?;
    }
    Ok(if fits { first } else { 0 })
}
