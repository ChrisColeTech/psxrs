//! gfx10 instructions as the records the translator takes. An opcode gets here by a row in
//! one of these tables, never by its name. A row says one of two things: the gfx7 rule it
//! names was checked to mean the same, or the operation has a rule of its own
//! (`Class::Gfx10`), which no gfx7 rule can take. Everything else is refused.

mod atomic;
mod compares;
mod export;
mod format_rows;
mod half;
mod image;
mod memory;
mod operands;
mod program_control;
mod scalar;
mod sdwa;
mod typed;
mod vector;
mod vector_rows;

use crate::constants::DWORD_BYTES;
use crate::constants::gfx10::{FIELD_LOWERING, NOT_LOWERED};
use crate::constants::gfx10_opcodes::OPERATIONS;
use crate::model::gfx10::{self, Encoding};
use crate::model::{Class, Control, Error, Generation, Instruction, Operand, Packed};

/// A refusal of this instruction by mnemonic and word offset; the error has the byte offset.
pub(super) fn refuse(
    instruction: &gfx10::Instruction,
    field: &'static str,
    reason: impl std::fmt::Display,
) -> Error {
    let word = instruction.offset / DWORD_BYTES;
    let text = format!("{}: {reason} (word 0x{word:x})", instruction.mnemonic());
    Error::decode(Generation::Gfx10, instruction.offset, field, text)
}

fn no_rule(instruction: &gfx10::Instruction) -> Error {
    refuse(instruction, FIELD_LOWERING, NOT_LOWERED)
}

/// The record with its operands and no control.
fn record(
    instruction: &gfx10::Instruction,
    class: Class,
    opcode: u16,
) -> Result<Instruction, Error> {
    let mut lowered = Instruction {
        offset: instruction.offset,
        dwords: instruction.dwords,
        class,
        opcode,
        destination: Operand::None,
        sources: [Operand::None; 4],
        control: Control::None,
    };
    if let Some(destination) = instruction.destination {
        lowered.destination = operands::destination(instruction, destination)?;
    }
    for (slot, source) in lowered.sources.iter_mut().zip(&instruction.sources) {
        *slot = operands::source(*source);
    }
    Ok(lowered)
}

/// The record of an operation with a rule of its own.
fn own_record(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let row = OPERATIONS
        .iter()
        .position(|row| std::ptr::eq(row, instruction.operation))
        .and_then(|row| u16::try_from(row).ok())
        .ok_or_else(|| no_rule(instruction))?;
    record(instruction, Class::Gfx10, row)
}

/// Lowers one instruction, or refuses it.
pub(crate) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    match instruction.encoding {
        Encoding::Sop2 | Encoding::Sop1 | Encoding::Sopc | Encoding::Sopp | Encoding::Sopk => {
            scalar::lower(instruction)
        }
        Encoding::Mubuf if typed::small_format(instruction.opcode).is_some() => {
            typed::lower(instruction)
        }
        Encoding::Mubuf if atomic::is_atomic(instruction.opcode) => atomic::lower(instruction),
        Encoding::Smem | Encoding::Mubuf => memory::lower(instruction),
        Encoding::Mtbuf => typed::lower(instruction),
        Encoding::Vop1 | Encoding::Vop2 | Encoding::Vopc | Encoding::Vop3 => {
            vector::lower(instruction)
        }
        Encoding::Vintrp => vector::interpolate(instruction),
        Encoding::Vop3p => packed(instruction),
        Encoding::Mimg => image::lower(instruction),
        Encoding::Exp => export::lower(instruction),
        // Global loads and the data share: the operation's own record, its sources the
        // registers it reads (global: the address VGPR and the SGPR pair; DS: address, data,
        // data), and the encoded offset or the two offsets (`Control::Immediate`).
        Encoding::Flat | Encoding::Ds => with_offsets(instruction),
    }
}

/// VOP3P: the operation's own record with its selects and negations.
fn packed(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let gfx10::Control::Packed {
        op_sel,
        op_sel_hi,
        neg_lo,
        neg_hi,
        clamp,
    } = instruction.control
    else {
        return Err(no_rule(instruction));
    };
    let mut lowered = own_record(instruction)?;
    lowered.control = Control::Packed(Packed {
        op_sel,
        op_sel_hi,
        neg_lo,
        neg_hi,
        clamp,
    });
    Ok(lowered)
}

fn with_offsets(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let mut lowered = own_record(instruction)?;
    if let gfx10::Control::Immediate(offsets) = instruction.control {
        lowered.control = Control::Immediate(offsets);
    }
    Ok(lowered)
}
