//! Where the command processor goes next: a jump to another buffer (`INDIRECT_BUFFER`), a skip
//! of the packets that follow when a word in memory is 0 (`COND_EXEC`), and a rewind that holds
//! the parser until its packet is valid (`REWIND`). Each has its patch, which changes a packet
//! already written. A patch checks only the opcode and answers the invalid-packet error for
//! another packet or none; the arguments are not checked, as in the library.
//!
//! - Jump, 4 words: the target (low two bits kept by the patch), its high half, and the
//!   control: the size in words (bits 0-19), chain (20), the cache policy (28-29), and the
//!   fixed bits `0x0f20_0000` on the graphics queue, `0x0f90_0000` on a compute queue, which
//!   always chains.
//! - Conditional execution, 5 words: the address (low two bits cleared), its high half, 0, and
//!   the words to skip (14 bits). Its patch sets them to the words from the packet's end to
//!   `end`, on the low 32 bits of the distance.
//! - Rewind, 2 words: valid (bit 31) and offload (bit 24, compute queues only).
//!
//! reference-matched: rps5e `agc/builders.rs:580-660`, `agc/patch.rs:144-200,259-288`.

use super::object::word;
use super::packets::{header, high, low, packet};
use super::registers::{INVALID_PACKET, is_packet};
use super::{Row, value};
use crate::gnm_packets::write;
use crate::{Args, RegistryError};

pub(super) const JUMP: u32 = 0x3f;
pub(super) const COND_EXEC: u32 = 0x22;
pub(super) const REWIND: u32 = 0x59;
const GRAPHICS_JUMP: u32 = 0x0f20_0000;
const COMPUTE_JUMP: u32 = 0x0f90_0000;
const SIZE: u32 = 0xf_ffff;
const COUNT: u32 = 0x3fff;
const VALID: u32 = 1 << 31;
const OFFLOAD: u32 = 1 << 24;

/// Their sizes are in `sizes`.
pub(super) const FUNCTIONS: [Row; 11] = [
    ("xSAR0LTcRKM", "sceAgcDcbJump", 5, dcb_jump),
    ("e1DFTg+Sd8U", "sceAgcAcbJump", 4, acb_jump),
    (
        "Ikfdt-rIqCE",
        "sceAgcJumpPatchSetTarget_0300",
        4,
        jump_target,
    ),
    ("BIPexNBSGog", "sceAgcDcbCondExec", 3, cond_exec),
    ("qyM2bxYFPAk", "sceAgcAcbCondExec", 3, cond_exec),
    ("ORWsxIbk4TE", "sceAgcCondExecPatchSetEnd", 2, cond_exec_end),
    (
        "k-JpyR2dYAM",
        "sceAgcAsyncCondExecPatchSetEnd",
        2,
        cond_exec_end,
    ),
    ("zfcxg-ewMK8", "sceAgcDcbRewind", 2, |args| {
        rewind(args, value(args, 1), 0)
    }),
    ("DwICrVxerkY", "sceAgcAcbRewind", 3, |args| {
        rewind(args, value(args, 1) & 0xff, value(args, 2) & 0xff)
    }),
    (
        "ziVA3whp3p4",
        "sceAgcRewindPatchSetRewindState",
        2,
        rewind_state,
    ),
    (
        "eWaWyFegzgQ",
        "sceAgcAsyncRewindPatchSetRewindState",
        2,
        rewind_state,
    ),
];

fn jump(args: &dyn Args, control: u32, target: u64, words: u64) -> Result<u64, RegistryError> {
    let control = control | low(words) & SIZE;
    packet(
        args,
        &[header(JUMP, 4, 0), low(target) & !3, high(target), control],
    )
}

/// `(buffer, mode, cache, target, words)`: mode 1 chains, 0 calls.
fn dcb_jump(args: &dyn Args) -> Result<u64, RegistryError> {
    let (mode, cache) = (low(value(args, 1)) & 1, low(value(args, 2)) & 3);
    let control = GRAPHICS_JUMP | cache << 28 | mode << 20;
    jump(args, control, value(args, 3), value(args, 4))
}

/// `(buffer, cache, target, words)`: always a chain.
fn acb_jump(args: &dyn Args) -> Result<u64, RegistryError> {
    let control = COMPUTE_JUMP | (low(value(args, 1)) & 3) << 28;
    jump(args, control, value(args, 2), value(args, 3))
}

/// Keeps `mask`'s complement of the word at `address` and puts `bits` in the rest.
fn patch_bits(args: &dyn Args, address: u64, mask: u32, bits: u32) -> Result<(), RegistryError> {
    let old = word(args, address)?;
    write(args, address, &[old & !mask | bits & mask])
}

/// `(packet, cache, target, words)`: keeps the mode and the fixed bits.
fn jump_target(args: &dyn Args) -> Result<u64, RegistryError> {
    let at = value(args, 0);
    if !is_packet(args, at, JUMP)? {
        return Ok(INVALID_PACKET);
    }
    let (cache, target, words) = (low(value(args, 1)) & 3, value(args, 2), low(value(args, 3)));
    patch_bits(args, at + 4, !3, low(target))?;
    write(args, at + 8, &[high(target)])?;
    patch_bits(
        args,
        at + 12,
        0x3000_0000 | SIZE,
        cache << 28 | words & SIZE,
    )?;
    Ok(0)
}

/// `(buffer, address, words)`.
fn cond_exec(args: &dyn Args) -> Result<u64, RegistryError> {
    let (address, count) = (value(args, 1), low(value(args, 2)));
    let words = [
        header(COND_EXEC, 5, 0),
        low(address) & !3,
        high(address),
        0,
        count & COUNT,
    ];
    packet(args, &words)
}

/// `(packet, end)`.
fn cond_exec_end(args: &dyn Args) -> Result<u64, RegistryError> {
    let (at, end) = (value(args, 0), value(args, 1));
    if !is_packet(args, at, COND_EXEC)? {
        return Ok(INVALID_PACKET);
    }
    let words = (low(end).wrapping_sub(low(at)) >> 2).wrapping_sub(5);
    patch_bits(args, at + 16, COUNT, words)?;
    Ok(0)
}

fn rewind(args: &dyn Args, valid: u64, offload: u64) -> Result<u64, RegistryError> {
    let mut control = 0;
    if valid & 1 != 0 {
        control |= VALID;
    }
    if offload & 1 != 0 {
        control |= OFFLOAD;
    }
    packet(args, &[header(REWIND, 2, 0), control])
}

/// `(packet, valid)`: only the valid bit changes.
fn rewind_state(args: &dyn Args) -> Result<u64, RegistryError> {
    let at = value(args, 0);
    if !is_packet(args, at, REWIND)? {
        return Ok(INVALID_PACKET);
    }
    let valid = if value(args, 1) & 1 != 0 { VALID } else { 0 };
    patch_bits(args, at + 4, VALID, valid)?;
    Ok(0)
}
