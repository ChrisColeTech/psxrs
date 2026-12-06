//! Global loads with a scalar base: the address is a 64-bit pointer in an SGPR pair, plus the
//! 32-bit VGPR, unsigned, plus the signed 12-bit offset. The pointer must be one the draw (or
//! dispatch) can work out before the program runs, from its words and constants
//! (`draw_known`). The module then reads the memory as a V# built from it, which the draw
//! binds like any built V# (`CompiledShader::built_descriptors`): the low 48 bits (the GPU's
//! addresses have 48) of the pointer less 2,048, which the most negative offset reaches, as
//! its base; no stride, `GLOBAL_WINDOW_BYTES` bytes, raw range check.
//!
//! **The window is this module's limit, not the console's.** A pointer comes with no size,
//! and the console reads whatever is mapped there. Here a load outside the window reads 0
//! (the device's robust buffer access), and a window that reaches unmapped memory stops the
//! draw by name: both are unproven against the console. An address that isn't a multiple of four takes the dword it
//! falls in.

use crate::constants::gfx10::{FIELD_FLAT, GLOBAL_CONTROL, GLOBAL_WINDOW_BYTES};
use crate::constants::gfx10_opcodes::flat;
use crate::model::{
    BinaryOp as Op, Control, Domain, Error, Instruction, Operand, ValueId, ValueKind, ValueType,
};
use crate::translate::Translator;

/// The loads and the dwords each moves.
const LOADS: [(u16, u8); 4] = [
    (flat::GLOBAL_LOAD_DWORD, 1),
    (flat::GLOBAL_LOAD_DWORDX2, 2),
    (flat::GLOBAL_LOAD_DWORDX3, 3),
    (flat::GLOBAL_LOAD_DWORDX4, 4),
];
/// The encoded offset's width; it is signed.
const OFFSET_BITS: u32 = 12;
/// How far before the pointer the most negative offset reaches.
const BEFORE: u32 = 1 << (OFFSET_BITS - 1);
/// A compare's outcome mask: less.
const LESS: u8 = 0b001;

fn next(operand: Operand) -> Option<Operand> {
    match operand {
        Operand::Sgpr(number) => Some(Operand::Sgpr(number.checked_add(1)?)),
        Operand::VccLo => Some(Operand::VccHi),
        _ => None,
    }
}

impl Translator<'_> {
    /// The memory behind the pointer in `base` and the register after it.
    fn global_buffer(
        &mut self,
        instruction: &Instruction,
        base: Operand,
    ) -> Result<ValueId, Error> {
        let Some(high) = next(base) else {
            let reason = format!("a pointer in {base:?} has no rule");
            return Err(self.error(instruction, FIELD_FLAT, reason));
        };
        let (low, high) = (self.read(instruction, base)?, self.read(instruction, high)?);
        if !self.draw_known(low) || !self.draw_known(high) {
            let reason = "the pointer depends on more than the draw's words and constants";
            return Err(self.error(instruction, FIELD_FLAT, reason));
        }
        // The window starts `BEFORE` bytes before the pointer, which a negative offset reads.
        let below = self.constant(BEFORE)?;
        let borrow = self.compare_values(Domain::Unsigned, LESS, low, below)?;
        let (one, zero) = (self.constant(1)?, self.constant(0)?);
        let borrow = self.select(borrow, one, zero)?;
        let low = self.binary(Op::Subtract, low, below)?;
        let high = self.binary(Op::Subtract, high, borrow)?;
        let high = self.with(Op::And, high, 0xffff)?;
        let window = self.constant(GLOBAL_WINDOW_BYTES)?;
        let control = self.constant(GLOBAL_CONTROL)?;
        let descriptor = [low, high, window, control];
        self.resource(ValueType::Buffer, ValueKind::BuiltBuffer { descriptor })
    }

    pub(super) fn global_load(
        &mut self,
        instruction: &Instruction,
        number: u16,
    ) -> Result<(), Error> {
        let Some((_, dwords)) = LOADS.iter().find(|row| row.0 == number) else {
            return Err(self.untranslated(instruction));
        };
        let Operand::Vgpr(data) = instruction.destination else {
            return Err(self.untranslated(instruction));
        };
        let encoded = match instruction.control {
            Control::Immediate(offset) => u32::from(offset),
            _ => 0,
        };
        let spare = u32::BITS - OFFSET_BITS;
        let offset = ((encoded << spare).cast_signed() >> spare).cast_unsigned();
        if instruction.sources[1] == Operand::None {
            return self.guest_load(instruction, (data, *dwords), offset.cast_signed());
        }
        let buffer = self.global_buffer(instruction, instruction.sources[1])?;
        let offset = offset.wrapping_add(BEFORE);
        let address = self.read(instruction, instruction.sources[0])?;
        let mut loaded = Vec::new();
        for index in 0..u32::from(*dwords) {
            let bytes = self.with(Op::Add, address, offset.wrapping_add(4 * index))?;
            let dword = self.with(Op::ShiftRightLogical, bytes, 2)?;
            loaded.push(self.word(ValueKind::BufferWord { buffer, dword })?);
        }
        // Every address before any register is written: the destination may be the address.
        for (step, value) in (0u8..).zip(loaded) {
            self.write(instruction, Operand::Vgpr(data.wrapping_add(step)), value)?;
        }
        Ok(())
    }
}
