//! Rules for the operations gfx7 lacks or defines differently. Each is chosen by its row in
//! the gfx10 opcode table; `formats/gfx10/lower` decides which ones get here.

mod buffer_address;
mod buffer_store;
mod color;
mod component;
mod encode;
mod formatted;
mod image;
mod lanes;
mod layer;
mod pack;
mod scalar;
mod vector;

use super::Translator;
use crate::constants::gfx10_opcodes::{OPERATIONS, mubuf, sop2, vop1, vop2, vop3, vopc};
use crate::model::{Control, Error, Instruction};

/// Outcome masks of a compare, beside those in `constants`.
const COMPARE_EQUAL: u8 = 0b010;
const COMPARE_GREATER: u8 = 0b100;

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
            ("sop2", sop2::S_BFE_U64) => self.scalar_long_field(instruction),
            ("sop2", sop2::S_LSHL4_ADD_U32) => self.shift_add(instruction),
            ("sop2", sop2::S_MUL_HI_U32) => self.scalar_high_product(instruction),
            ("vop1", vop1::V_READFIRSTLANE_B32) => self.first_lane(instruction),
            // gfx10 numbers these five as gfx7 does.
            (
                "vopc",
                number @ (vopc::V_CMPX_LT_F32
                | vopc::V_CMPX_GT_F32
                | vopc::V_CMPX_GE_F32
                | vopc::V_CMPX_EQ_U32
                | vopc::V_CMPX_GT_U32),
            ) => self.compare_exec(instruction, number),
            operation if vector::chained(operation).is_some() => {
                self.gfx10_vector(instruction, operation, false)
            }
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
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_X) => self.formatted_load(instruction, 1),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_XY) => self.formatted_load(instruction, 2),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_XYZ) => self.formatted_load(instruction, 3),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_XYZW) => self.formatted_load(instruction, 4),
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_X) => self.formatted_store(instruction, 1),
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_XY) => self.formatted_store(instruction, 2),
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_XYZW) => self.formatted_store(instruction, 4),
            ("mubuf", mubuf::BUFFER_LOAD_DWORD) => self.buffer_dwords(instruction, 1, false),
            ("mubuf", mubuf::BUFFER_LOAD_DWORDX4) => self.buffer_dwords(instruction, 4, false),
            ("mubuf", mubuf::BUFFER_STORE_DWORDX4) => self.buffer_dwords(instruction, 4, true),
            _ => Err(self.untranslated(instruction)),
        }
    }
}
