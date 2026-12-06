//! Buffer atomics (MUBUF 48-64 and their 64-bit forms 80-96). A rule exists for the 32-bit
//! updates whose outcome no order of threads changes; `glc` returns the dword each lane found,
//! which is that of one order of them, as on the console (the lead's decision, 2026-12-05).

use super::{no_rule, own_record, refuse};
use crate::constants::gfx10::FIELD_BUFFER_FLAGS;
use crate::constants::gfx10_opcodes::mubuf;
use crate::model::gfx10::{self, Encoding};
use crate::model::{BufferControl, Control, Error, Instruction, Operand};

/// The 32-bit updates with a rule.
const UPDATES: [u16; 9] = [
    mubuf::BUFFER_ATOMIC_ADD,
    mubuf::BUFFER_ATOMIC_SUB,
    mubuf::BUFFER_ATOMIC_SMIN,
    mubuf::BUFFER_ATOMIC_UMIN,
    mubuf::BUFFER_ATOMIC_SMAX,
    mubuf::BUFFER_ATOMIC_UMAX,
    mubuf::BUFFER_ATOMIC_AND,
    mubuf::BUFFER_ATOMIC_OR,
    mubuf::BUFFER_ATOMIC_XOR,
];
/// Whose outcome depends on the order threads run them in.
const ORDERED: [u16; 5] = [
    mubuf::BUFFER_ATOMIC_SWAP,
    mubuf::BUFFER_ATOMIC_CMPSWAP,
    mubuf::BUFFER_ATOMIC_INC,
    mubuf::BUFFER_ATOMIC_DEC,
    mubuf::BUFFER_ATOMIC_FCMPSWAP,
];

/// Whether the opcode is a buffer atomic (every row from swap to the 64-bit float maximum).
pub(super) fn is_atomic(opcode: u16) -> bool {
    (mubuf::BUFFER_ATOMIC_SWAP..=mubuf::BUFFER_ATOMIC_FMAX_X2).contains(&opcode)
}

/// The record of a dword store: the data register (also the destination with `glc`), then
/// the address (a placeholder with neither `offen` nor `idxen`), the V# and the scalar offset.
pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let opcode = instruction.opcode;
    let reason = if ORDERED.contains(&opcode) {
        "its outcome depends on the order threads run it in: no rule"
    } else if opcode > mubuf::BUFFER_ATOMIC_FMAX {
        "a 64-bit atomic has no rule"
    } else if !UPDATES.contains(&opcode) {
        "a float minimum or maximum has no rule"
    } else {
        ""
    };
    if !reason.is_empty() {
        return Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason));
    }
    let (Encoding::Mubuf, gfx10::Control::Buffer(control)) =
        (instruction.encoding, instruction.control)
    else {
        return Err(no_rule(instruction));
    };
    if control.device_coherent {
        let reason = "dlc has no rule";
        return Err(refuse(instruction, FIELD_BUFFER_FLAGS, reason));
    }
    let mut lowered = own_record(instruction)?;
    let [data, rest @ ..] = lowered.sources;
    let [address, resource, scalar] = match control.offset_enable || control.index_enable {
        true => rest,
        false => [Operand::Vgpr(0), rest[0], rest[1]],
    };
    lowered.destination = data;
    lowered.sources = [address, resource, scalar, Operand::None];
    lowered.control = Control::Buffer(BufferControl {
        offset: control.offset,
        offset_enable: control.offset_enable,
        index_enable: control.index_enable,
        globally_coherent: control.globally_coherent,
        system_coherent: control.system_coherent,
        ..BufferControl::default()
    });
    Ok(lowered)
}
