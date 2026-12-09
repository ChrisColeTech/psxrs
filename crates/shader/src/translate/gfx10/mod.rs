//! Rules for the operations gfx7 lacks or defines differently. Each is chosen by its row in
//! the gfx10 opcode table; `formats/gfx10/lower` decides which ones get here.

mod classes;
mod color;
mod component;
mod depth_export;
mod exec;
mod formatted;
mod formatted_store;
mod global;
mod guest;
mod half_interpolation;
mod half_ops;
mod half_parts;
mod half_round;
mod halves;
mod image;
mod image_atomic;
mod image_read;
mod image_store;
mod lane_slots;
mod lane_spills;
mod lanes;
mod layer;
mod pack;
mod packed;
mod permlane;
mod quad_mask;
mod relative;
mod scalar;
mod scalar_bits;
mod scalar_math;
mod scalar_ops;
mod shared_narrow;
mod shared_ops;
pub(in crate::translate) mod shared_rows;
mod slot_store;
mod typed_buffer;
mod vector;
mod vector_ops;
mod wide_shift;

pub(super) use depth_export::Carried;

use super::Translator;
use crate::constants::gfx10_opcodes::{
    OPERATIONS, ds, mubuf, sop1, sop2, sopp, vop1, vop2, vop3, vopc,
};
use crate::model::{Control, Error, Instruction};

/// Outcome masks of a compare, beside those in `constants`.
pub(crate) use crate::constants::{COMPARE_EQUAL, COMPARE_GREATER};

/// Whether a VOPC number is a `v_cmpx_*` (bit 4 of its outcome group).
fn instruction_writes_exec(number: u16) -> bool {
    OPERATIONS
        .iter()
        .any(|row| row.class == "vopc" && row.number == number && row.writes_only_exec())
}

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
        if let Control::Permlane(flags) = instruction.control {
            let cross = operation == ("vop3", vop3::V_PERMLANEX16_B32);
            return self.permlane(instruction, cross, flags);
        }
        if let Control::HalfInterpolate(control) = instruction.control {
            let second = operation == ("vop3", vop3::V_INTERP_P2_F16);
            return self.half_interpolation(instruction, control, second);
        }
        match operation {
            ("flat", number) => self.global_load(instruction, number),
            ("vop3p", number) => self.packed(instruction, number),
            operation if half_ops::has_rule(instruction) => {
                self.half_operation(instruction, operation)
            }
            ("ds", ds::DS_BPERMUTE_B32) => self.backward_permute(instruction),
            ("ds", number) if shared_rows::has_rule(number) => {
                self.data_share_row(instruction, number)
            }
            ("sopp", sopp::S_BARRIER) => self.group_barrier(instruction),
            ("sop2", sop2::S_BFE_U32) => self.scalar_field(instruction),
            ("sop2", sop2::S_BFE_U64) => self.scalar_long_field(instruction),
            ("sop2", sop2::S_LSHL_B64) => self.scalar_long_shift(instruction),
            ("sop2", sop2::S_MUL_HI_U32) => self.scalar_high_product(instruction),
            ("sop2", number) if exec::logic_rule(number).is_some() => {
                let wide = number == sop2::S_XNOR_B64;
                let rule =
                    exec::logic_rule(number).ok_or_else(|| self.untranslated(instruction))?;
                self.logic32(instruction, rule, wide)
            }
            ("sop1", sop1::S_NOT_B32) => self.not32(instruction),
            ("sop1", sop1::S_GETPC_B64) => self.program_address(instruction),
            ("sop1", sop1::S_FF1_I32_B32 | sop1::S_FF1_I32_B64)
                if self.waterfall_first_remaining(instruction) =>
            {
                Ok(())
            }
            ("sop1", sop1::S_WQM_B32) => self.whole_quads32(instruction),
            ("sop1", number @ (sop1::S_QUADMASK_B32 | sop1::S_QUADMASK_B64)) => {
                self.quad_mask(instruction, number)
            }
            ("sop1", number) if exec::exec_rule(number).is_some() => {
                let rule = exec::exec_rule(number).ok_or_else(|| self.untranslated(instruction))?;
                self.exec_update(instruction, rule)
            }
            operation @ ("sop1" | "sop2" | "sopc" | "sopk", _) => {
                self.scalar_integer(instruction, operation)
            }
            ("vop1", vop1::V_READFIRSTLANE_B32) => self.first_lane(instruction),
            ("vop1", vop1::V_MOVRELS_B32 | vop1::V_MOVRELD_B32) => self.relative_move(instruction),
            ("vop3", vop3::V_CVT_PK_U8_F32) => self.byte_pack(instruction),
            ("vop3", vop3::V_READLANE_B32) => self.read_lane(instruction),
            ("vop3", vop3::V_WRITELANE_B32) => self.write_lane(instruction),
            ("vopc", vopc::V_CMP_CLASS_F32) => self.class_compare(instruction, false),
            ("vopc", vopc::V_CMPX_CLASS_F32) => self.class_compare(instruction, true),
            // Every other `v_cmpx_*`: gfx10 numbers its outcomes as gfx7 does.
            ("vopc", number) if instruction_writes_exec(number) => {
                self.compare_exec(instruction, number)
            }
            ("vop3", n @ (vop3::V_LSHLREV_B64 | vop3::V_LSHRREV_B64 | vop3::V_ASHRREV_I64)) => {
                self.wide_shift(instruction, n)
            }
            operation if vector_ops::integer(operation) => {
                self.gfx10_integer(instruction, operation)
            }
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
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_X) => self.formatted_store(instruction, 1),
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_XY) => self.formatted_store(instruction, 2),
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_XYZ) => self.formatted_store(instruction, 3),
            ("mubuf", mubuf::BUFFER_STORE_FORMAT_XYZW) => self.formatted_store(instruction, 4),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_X) => self.formatted_load(instruction, 1),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_XY) => self.formatted_load(instruction, 2),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_XYZ) => self.formatted_load(instruction, 3),
            ("mubuf", mubuf::BUFFER_LOAD_FORMAT_XYZW) => self.formatted_load(instruction, 4),
            (
                "mubuf",
                mubuf::BUFFER_LOAD_UBYTE
                | mubuf::BUFFER_LOAD_SBYTE
                | mubuf::BUFFER_LOAD_USHORT
                | mubuf::BUFFER_LOAD_SSHORT,
            ) => self.typed_buffer_load(instruction, 1),
            ("mubuf", number) if number >= mubuf::BUFFER_ATOMIC_SWAP => {
                self.buffer_atomic(instruction, number)
            }
            ("mtbuf", number) => {
                let channels = number.checked_add(1).and_then(|it| u8::try_from(it).ok());
                let channels = channels.ok_or_else(|| self.untranslated(instruction))?;
                self.typed_buffer_load(instruction, channels)
            }
            _ => self.more_operation(instruction, operation),
        }
    }
}
