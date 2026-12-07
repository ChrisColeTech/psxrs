//! The vector rows added for GTA VI's compute programs (W-BUFFERS).

use super::{own_record, refuse};
use crate::constants::gfx10::FIELD_FORM;
use crate::constants::gfx10_opcodes::{vop1 as own1, vop2 as own2, vop3 as own3};
use crate::constants::opcodes::vop;
use crate::model::gfx10::{self, Control as Own};
use crate::model::{Control, Error, HalfInterpolation, Instruction, LaneFlags};

/// The 64-bit integer compares (0xa0-0xa7 and 0xe0-0xe7; `v_cmpx_*` at 0xb0-0xb7 and
/// 0xf0-0xf7), which `translate/gfx10/wide_compare.rs` translates.
pub(super) fn wide_compare((class, number): (&str, u16)) -> bool {
    class == "vopc" && matches!(number >> 4, 0xa | 0xb | 0xe | 0xf) && number & 8 == 0
}

/// `v_interp_p1ll_f16` and `v_interp_p2_f16` (`translate/gfx10/half_interpolation.rs`).
pub(super) fn half_interpolation(
    instruction: &gfx10::Instruction,
) -> Option<Result<Instruction, Error>> {
    let Own::HalfInterpolate {
        attribute,
        channel,
        high,
        high_result,
    } = instruction.control
    else {
        return None;
    };
    Some(own_record(instruction).map(|mut lowered| {
        lowered.control = Control::HalfInterpolate(HalfInterpolation {
            attribute,
            channel,
            high,
            high_result,
        });
        lowered
    }))
}

/// `v_permlane16_b32` and `v_permlanex16_b32` (`translate/gfx10/permlane.rs`): `op_sel` bit 0
/// is `fi`, bit 1 `bound_ctrl`; the others, and any modifier, are refused.
pub(super) fn permlane(instruction: &gfx10::Instruction) -> Option<Result<Instruction, Error>> {
    let key = (instruction.operation.class, instruction.operation.number);
    if ![
        ("vop3", own3::V_PERMLANE16_B32),
        ("vop3", own3::V_PERMLANEX16_B32),
    ]
    .contains(&key)
    {
        return None;
    }
    let Own::Output {
        output: 0,
        clamp: false,
        halves: halves @ 0..=3,
    } = instruction.control
    else {
        return Some(Err(refuse(instruction, FIELD_FORM, "op_sel past bit 1")));
    };
    let modified = |source: &gfx10::Operand| source.absolute || source.negate;
    if instruction.sources.iter().any(modified) {
        return Some(Err(refuse(instruction, FIELD_FORM, "a source modifier")));
    }
    Some(own_record(instruction).map(|mut lowered| {
        lowered.control = Control::Permlane(LaneFlags {
            fetch_inactive: halves & 1 != 0,
            bound_zero: halves & 2 != 0,
        });
        lowered
    }))
}

/// Operations that are gfx7's, with gfx7's rule (`translate/vector_tables.rs`,
/// `vector_composite.rs`, `vector_carry.rs`, `cube.rs`). gfx10 only renames the carry forms,
/// whose carry it names as gfx7's long forms do. The 16-bit float conversions are not here:
/// gfx10 keeps the other half of a 16-bit result, where gfx7 clears it (`lower/half.rs`).
#[rustfmt::skip]
pub(super) const SAME_MORE: [(&str, u16, u16); 30] = [
    ("vop3", own3::V_MAD_U64_U32, vop::V_MAD_U64_U32),
    ("vop3", own3::V_ADD_CO_U32, vop::V_ADD_I32),
    ("vop3", own3::V_SUB_CO_U32, vop::V_SUB_I32),
    ("vop3", own3::V_SUBREV_CO_U32, vop::V_SUBREV_I32),
    ("vop2", own2::V_SUBREV_CO_CI_U32, vop::V_SUBBREV_U32),
    ("vop1", own1::V_CVT_OFF_F32_I4, vop::V_CVT_OFF_F32_I4),
    ("vop1", own1::V_CVT_F32_UBYTE0, vop::V_CVT_F32_UBYTE0),
    ("vop1", own1::V_CVT_F32_UBYTE1, vop::V_CVT_F32_UBYTE1),
    ("vop1", own1::V_CVT_F32_UBYTE2, vop::V_CVT_F32_UBYTE2),
    ("vop1", own1::V_CVT_F32_UBYTE3, vop::V_CVT_F32_UBYTE3),
    ("vop1", own1::V_RNDNE_F32, vop::V_RNDNE_F32),
    ("vop1", own1::V_NOT_B32, vop::V_NOT_B32),
    ("vop1", own1::V_BFREV_B32, vop::V_BFREV_B32),
    ("vop2", own2::V_MUL_LEGACY_F32, vop::V_MUL_LEGACY_F32),
    ("vop2", own2::V_MUL_I32_I24, vop::V_MUL_I32_I24),
    ("vop2", own2::V_MUL_U32_U24, vop::V_MUL_U32_U24),
    ("vop2", own2::V_MIN_I32, vop::V_MIN_I32),
    ("vop2", own2::V_MAX_I32, vop::V_MAX_I32),
    ("vop2", own2::V_MIN_U32, vop::V_MIN_U32),
    ("vop2", own2::V_MAX_U32, vop::V_MAX_U32),
    ("vop3", own3::V_MAD_LEGACY_F32, vop::V_MAD_LEGACY_F32),
    ("vop3", own3::V_MAD_I32_I24, vop::V_MAD_I32_I24),
    ("vop3", own3::V_MAD_U32_U24, vop::V_MAD_U32_U24),
    ("vop3", own3::V_CUBEID_F32, vop::V_CUBEID_F32),
    ("vop3", own3::V_CUBESC_F32, vop::V_CUBESC_F32),
    ("vop3", own3::V_CUBETC_F32, vop::V_CUBETC_F32),
    ("vop3", own3::V_CUBEMA_F32, vop::V_CUBEMA_F32),
    ("vop3", own3::V_MIN3_F32, vop::V_MIN3_F32),
    ("vop3", own3::V_MAX3_F32, vop::V_MAX3_F32),
    ("vop3", own3::V_BCNT_U32_B32, vop::V_BCNT_U32_B32),
];

/// Operations with a rule in `translate/gfx10/vector_ops.rs`, besides every `v_cmpx_*` and
/// the class compares.
#[rustfmt::skip]
pub(super) const OWN_MORE: [(&str, u16); 25] = [
    ("vop3", own3::V_LDEXP_F32), ("vop1", own1::V_CVT_RPI_I32_F32),
    ("vop1", own1::V_MOVRELS_B32), ("vop1", own1::V_MOVRELD_B32),
    ("vop3", own3::V_CVT_PK_U8_F32),
    ("vop3", own3::V_READLANE_B32), ("vop3", own3::V_WRITELANE_B32),
    ("vop3", own3::V_MBCNT_LO_U32_B32), ("vop3", own3::V_MBCNT_HI_U32_B32),
    ("vop1", own1::V_FFBH_U32), ("vop1", own1::V_FFBL_B32), ("vop1", own1::V_FFBH_I32),
    ("vop3", own3::V_BFE_I32), ("vop3", own3::V_ALIGNBIT_B32), ("vop3", own3::V_ALIGNBYTE_B32),
    ("vop3", own3::V_MIN3_I32), ("vop3", own3::V_MIN3_U32), ("vop3", own3::V_MAX3_I32),
    ("vop3", own3::V_MAX3_U32), ("vop3", own3::V_MED3_I32), ("vop3", own3::V_MED3_U32),
    ("vop3", own3::V_BFM_B32), ("vop3", own3::V_LSHLREV_B64), ("vop3", own3::V_LSHRREV_B64),
    ("vop3", own3::V_ASHRREV_I64),
];
