use super::compares::same_compare;
use super::sdwa;
use super::vector_rows::{OWN_MORE, SAME_MORE};
use super::{no_rule, operands, own_record, record};
use crate::constants::gfx10_opcodes::{
    vintrp as own_interp, vop1 as own1, vop2 as own2, vop3 as own3, vopc as ownc,
};
use crate::constants::opcodes::{vintrp, vop};
use crate::model::gfx10;
use crate::model::{Class, Control, Dpp, Error, Instruction};

/// The opcode's class and number in the table, whatever form it was read from, and the gfx7
/// opcode that does the same.
const SAME: [(&str, u16, u16); 39] = [
    ("vop1", own1::V_CVT_F32_U32, vop::V_CVT_F32_U32),
    ("vop1", own1::V_RCP_IFLAG_F32, vop::V_RCP_IFLAG_F32),
    ("vop2", own2::V_LSHRREV_B32, vop::V_LSHRREV_B32),
    ("vop2", own2::V_OR_B32, vop::V_OR_B32),
    ("vop2", own2::V_XOR_B32, vop::V_XOR_B32),
    ("vop2", own2::V_ADD_CO_CI_U32, vop::V_ADDC_U32),
    ("vop3", own3::V_BFE_U32, vop::V_BFE_U32),
    ("vop3", own3::V_BFI_B32, vop::V_BFI_B32),
    ("vop3", own3::V_MUL_LO_U32, vop::V_MUL_LO_U32),
    ("vop3", own3::V_MUL_HI_U32, vop::V_MUL_HI_U32),
    ("vop1", own1::V_MOV_B32, vop::V_MOV_B32),
    ("vop1", own1::V_CVT_F32_I32, vop::V_CVT_F32_I32),
    ("vop1", own1::V_CVT_U32_F32, vop::V_CVT_U32_F32),
    ("vop1", own1::V_CVT_I32_F32, vop::V_CVT_I32_F32),
    ("vop1", own1::V_TRUNC_F32, vop::V_TRUNC_F32),
    ("vop1", own1::V_CEIL_F32, vop::V_CEIL_F32),
    ("vop1", own1::V_FLOOR_F32, vop::V_FLOOR_F32),
    ("vop1", own1::V_EXP_F32, vop::V_EXP_F32),
    ("vop1", own1::V_LOG_F32, vop::V_LOG_F32),
    ("vop1", own1::V_RCP_F32, vop::V_RCP_F32),
    ("vop1", own1::V_RSQ_F32, vop::V_RSQ_F32),
    ("vop1", own1::V_SQRT_F32, vop::V_SQRT_F32),
    ("vop2", own2::V_CNDMASK_B32, vop::V_CNDMASK_B32),
    ("vop2", own2::V_ADD_F32, vop::V_ADD_F32),
    ("vop2", own2::V_SUB_F32, vop::V_SUB_F32),
    ("vop2", own2::V_SUBREV_F32, vop::V_SUBREV_F32),
    ("vop2", own2::V_MUL_F32, vop::V_MUL_F32),
    ("vop2", own2::V_MIN_F32, vop::V_MIN_F32),
    ("vop2", own2::V_MAX_F32, vop::V_MAX_F32),
    ("vop2", own2::V_ASHRREV_I32, vop::V_ASHRREV_I32),
    ("vop2", own2::V_LSHLREV_B32, vop::V_LSHLREV_B32),
    ("vop2", own2::V_AND_B32, vop::V_AND_B32),
    ("vop2", own2::V_MAC_F32, vop::V_MAC_F32),
    // The decoder lists the three sources in the order they are multiplied and added, so
    // the forms with a literal are the plain ones.
    ("vop2", own2::V_MADMK_F32, vop::V_MAD_F32),
    ("vop2", own2::V_MADAK_F32, vop::V_MAD_F32),
    ("vop2", own2::V_FMAAK_F32, vop::V_FMA_F32),
    ("vop3", own3::V_MAD_F32, vop::V_MAD_F32),
    ("vop3", own3::V_FMA_F32, vop::V_FMA_F32),
    ("vop3", own3::V_SAD_U32, vop::V_SAD_U32),
];

/// Operations with a rule in `translate/gfx10`, as has every `v_cmpx_*` (EXEC alone).
const OWN: [(&str, u16); 24] = [
    ("vop1", own1::V_READFIRSTLANE_B32),
    ("vop3", own3::V_AND_OR_B32),
    ("vop3", own3::V_OR3_B32),
    ("vop3", own3::V_XOR3_B32),
    ("vop3", own3::V_ADD3_U32),
    ("vop3", own3::V_LSHL_OR_B32),
    ("vop3", own3::V_ADD_LSHL_U32),
    ("vop3", own3::V_XAD_U32),
    ("vop1", own1::V_FRACT_F32),
    ("vop1", own1::V_SIN_F32),
    ("vop1", own1::V_COS_F32),
    ("vop1", own1::V_CVT_FLR_I32_F32),
    ("vop2", own2::V_ADD_NC_U32),
    ("vop2", own2::V_SUB_NC_U32),
    ("vop2", own2::V_SUBREV_NC_U32),
    ("vop2", own2::V_FMAC_F32),
    ("vop2", own2::V_CVT_PKRTZ_F16_F32),
    ("vop3", own3::V_MED3_F32),
    ("vop3", own3::V_MUL_HI_I32),
    ("vop3", own3::V_LSHL_ADD_U32),
    ("vop3", own3::V_CVT_PKNORM_I16_F32),
    ("vop3", own3::V_CVT_PKNORM_U16_F32),
    ("vop3", own3::V_CVT_PK_U16_U32),
    ("vop3", own3::V_CVT_PK_I16_I32),
];

/// The source and result modifiers, from whichever form has them, and the parts an SDWA form
/// reads and writes.
fn modifiers(instruction: &gfx10::Instruction) -> Result<Control, Error> {
    let control = modifiers_only(instruction)?;
    match &instruction.control {
        gfx10::Control::Sdwa(sdwa) if !sdwa::whole(sdwa) => sdwa::parts(instruction, sdwa, control),
        _ => Ok(control),
    }
}

fn modifiers_only(instruction: &gfx10::Instruction) -> Result<Control, Error> {
    let (output, clamp) = match &instruction.control {
        gfx10::Control::None | gfx10::Control::Dpp(_) => (0, false),
        gfx10::Control::Output { output, clamp, .. } => (*output, *clamp),
        gfx10::Control::Sdwa(control) => (control.output, control.clamp),
        _ => return Err(no_rule(instruction)),
    };
    let bits = |set: fn(&gfx10::Operand) -> bool| {
        let sources = instruction.sources.iter().enumerate();
        sources.fold(0, |bits, (index, source)| {
            bits | u8::from(set(source)) << index
        })
    };
    let (absolute, negate) = (bits(|source| source.absolute), bits(|source| source.negate));
    let key = (instruction.operation.class, instruction.operation.number);
    let names_mask = [
        ("vop2", own2::V_CNDMASK_B32),
        ("vop2", own2::V_ADD_CO_CI_U32),
        ("vop2", own2::V_SUBREV_CO_CI_U32),
    ];
    // A carry form with a named carry (VOP3b) reads it from the fourth source.
    let names_mask = names_mask.contains(&key) || instruction.carry.is_some();
    if !names_mask && (output, clamp, absolute, negate) == (0, false, 0, 0) {
        return Ok(Control::None);
    }
    // With modifiers present the translator reads the mask of a select, or the carry that
    // comes in, from the third source, where the gfx10 decoder always puts it.
    Ok(Control::Modifiers {
        absolute,
        negate,
        clamp,
        output,
    })
}

/// A DPP form: the operation's modifiers (DPP has no result modifiers) and the lanes it reads.
fn dpp(lanes: gfx10::DppControl, control: Control) -> Control {
    let (long, absolute, negate) = match control {
        Control::Modifiers {
            absolute, negate, ..
        } => (true, absolute, negate),
        _ => (false, 0, 0),
    };
    Control::Dpp(Dpp {
        lanes,
        long,
        absolute,
        negate,
    })
}

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    if super::half::has_rule(instruction.operation) {
        return super::half::lower(instruction);
    }
    if let Some(lowered) = super::vector_rows::permlane(instruction) {
        return lowered;
    }
    if let Some(lowered) = super::vector_rows::half_interpolation(instruction) {
        return lowered;
    }
    let key = (instruction.operation.class, instruction.operation.number);
    let same = SAME
        .iter()
        .chain(&SAME_MORE)
        .find(|row| (row.0, row.1) == key)
        .map(|row| row.2);
    let own = OWN.contains(&key)
        || OWN_MORE.contains(&key)
        || instruction.operation.writes_only_exec()
        || super::vector_rows::wide_compare(key)
        || key == ("vopc", ownc::V_CMP_CLASS_F32);
    let mut lowered = match same.or_else(|| same_compare(instruction.operation)) {
        Some(opcode) => record(instruction, Class::Vop, opcode)?,
        None if own => own_record(instruction)?,
        None => return Err(no_rule(instruction)),
    };
    lowered.control = modifiers(instruction)?;
    if let gfx10::Control::Dpp(lanes) = instruction.control {
        lowered.control = dpp(lanes, lowered.control);
    }
    // The translator takes the mask that a carry goes out to as the fourth source.
    if let Some(carry) = instruction.carry {
        lowered.sources[3] = operands::destination(instruction, carry)?;
    }
    Ok(lowered)
}

/// The two halves of an interpolation, with the barycentric weights as on gfx7.
pub(super) fn interpolate(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let opcode = match instruction.opcode {
        own_interp::V_INTERP_P1_F32 => vintrp::V_INTERP_P1_F32,
        own_interp::V_INTERP_P2_F32 => vintrp::V_INTERP_P2_F32,
        own_interp::V_INTERP_MOV_F32 => vintrp::V_INTERP_MOV_F32,
        _ => return Err(no_rule(instruction)),
    };
    let gfx10::Control::Interpolate { attribute, channel } = instruction.control else {
        return Err(no_rule(instruction));
    };
    let mut lowered = record(instruction, Class::Vintrp, opcode)?;
    lowered.control = Control::Interpolate { attribute, channel };
    Ok(lowered)
}
