//! Rules for the operations gfx7 lacks or defines differently. Each is chosen by its row in
//! the gfx10 opcode table; `formats/gfx10/lower` decides which ones get here.

mod color;
mod half;
mod image;
mod pack;
mod vector;

use super::Translator;
use crate::constants::gfx10_opcodes::{OPERATIONS, sop2, vop1, vop2, vop3, vopc};
use crate::constants::{COMPARE_LESS, COMPARE_NOT_EQUAL, SHIFT_MASK};
use crate::model::{BinaryOp, Control, Domain, Error, Instruction, ValueId};

/// Outcome masks of a compare, beside those in `constants`.
const COMPARE_EQUAL: u8 = 0b010;
const COMPARE_GREATER: u8 = 0b100;
/// `s_bfe_u32`'s second source: the field's first bit (bits 0-4) and width (bits 16-22).
const FIELD_WIDTH_SHIFT: u32 = 16;
const FIELD_WIDTH_MASK: u32 = 0x7f;

/// The class and number of a `Class::Gfx10` record's operation.
pub(super) fn operation(instruction: &Instruction) -> Option<(&'static str, u16)> {
    let row = OPERATIONS.get(usize::from(instruction.opcode))?;
    Some((row.class, row.number))
}

impl Translator<'_> {
    pub(super) fn gfx10(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if let Control::ShapedImage(control) = instruction.control {
            return self.shaped_image(instruction, control);
        }
        let Some(operation) = operation(instruction) else {
            return Err(self.untranslated(instruction));
        };
        match operation {
            ("sop2", sop2::S_BFE_U32) => self.scalar_field(instruction),
            // gfx10 numbers these three as gfx7 does.
            (
                "vopc",
                number @ (vopc::V_CMPX_LT_F32 | vopc::V_CMPX_GT_F32 | vopc::V_CMPX_GE_F32),
            ) => self.compare_exec(instruction, number),
            ("vop1", vop1::V_CVT_FLR_I32_F32)
            | (
                "vop2",
                vop2::V_ADD_NC_U32
                | vop2::V_SUB_NC_U32
                | vop2::V_SUBREV_NC_U32
                | vop2::V_CVT_PKRTZ_F16_F32,
            )
            | (
                "vop3",
                vop3::V_MUL_HI_I32
                | vop3::V_LSHL_ADD_U32
                | vop3::V_CVT_PKNORM_I16_F32
                | vop3::V_CVT_PKNORM_U16_F32
                | vop3::V_CVT_PK_U16_U32
                | vop3::V_CVT_PK_I16_I32,
            ) => self.gfx10_vector(instruction, operation, false),
            ("vop1", vop1::V_FRACT_F32 | vop1::V_SIN_F32 | vop1::V_COS_F32)
            | ("vop2", vop2::V_FMAC_F32)
            | ("vop3", vop3::V_MED3_F32) => self.gfx10_vector(instruction, operation, true),
            _ => Err(self.untranslated(instruction)),
        }
    }

    /// `s_bfe_u32`: the bits of the field, and SCC when any is set. A width of 32 or more
    /// takes the rest of the word.
    fn scalar_field(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let value = self.read(instruction, instruction.sources[0])?;
        let field = self.read(instruction, instruction.sources[1])?;
        let first = self.masked(field, 0, SHIFT_MASK)?;
        let width = self.masked(field, FIELD_WIDTH_SHIFT, FIELD_WIDTH_MASK)?;
        let shifted = self.binary(BinaryOp::ShiftRightLogical, value, first)?;
        let (one, word_bits) = (self.constant(1)?, self.constant(u32::BITS)?);
        let bit = self.binary(BinaryOp::ShiftLeft, one, width)?;
        let mask = self.binary(BinaryOp::Subtract, bit, one)?;
        let part = self.binary(BinaryOp::And, shifted, mask)?;
        let narrow = self.compare_values(Domain::Unsigned, COMPARE_LESS, width, word_bits)?;
        let result = self.select(narrow, part, shifted)?;
        self.write(instruction, instruction.destination, result)?;
        let zero = self.constant(0)?;
        let any = self.compare_values(Domain::Unsigned, COMPARE_NOT_EQUAL, result, zero)?;
        self.set_scc(instruction, any)
    }

    /// The bits `mask` of `value >> shift`.
    fn masked(&mut self, value: ValueId, shift: u32, mask: u32) -> Result<ValueId, Error> {
        let mask = self.constant(mask)?;
        let shifted = match shift {
            0 => value,
            _ => {
                let shift = self.constant(shift)?;
                self.binary(BinaryOp::ShiftRightLogical, value, shift)?
            }
        };
        self.binary(BinaryOp::And, shifted, mask)
    }
}
