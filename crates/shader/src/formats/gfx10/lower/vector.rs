use super::compares::same_compare;
use super::vector_rows::{OWN_MORE, SAME_MORE};
use super::{no_rule, operands, own_record, record, refuse};
use crate::constants::gfx10::FIELD_SDWA;
use crate::constants::gfx10_opcodes::{
    vintrp as own_interp, vop1 as own1, vop2 as own2, vop3 as own3, vopc as ownc,
};
use crate::constants::opcodes::{vintrp, vop};
use crate::model::gfx10::{self, SdwaControl, SdwaSelect, SdwaUnused};
use crate::model::{Class, Control, Error, Instruction};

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

/// Operations with a rule in `translate/gfx10`, which says how each differs. Every
/// `v_cmpx_*` has one too (it writes only EXEC).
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

/// The halves an addition takes of its sources, when it writes a whole dword. The decoder
/// refuses sign extension, so each is extended with zeros.
fn halves(instruction: &gfx10::Instruction) -> Option<Control> {
    let gfx10::Control::Sdwa(control) = instruction.control else {
        return None;
    };
    let key = (instruction.operation.class, instruction.operation.number);
    let plain = control.destination == Some((SdwaSelect::Dword, SdwaUnused::Pad))
        && (control.output, control.clamp) == (0, false);
    if key != ("vop2", own2::V_ADD_NC_U32) || !plain || whole(&control) {
        return None;
    }
    let mut parts = [None; 2];
    for (part, select) in parts.iter_mut().zip(control.sources) {
        *part = match select? {
            SdwaSelect::Word(half) => Some(half),
            SdwaSelect::Dword => None,
            SdwaSelect::Byte(_) => return None,
        };
    }
    Some(Control::Halves(parts))
}

/// An SDWA form whose every select is the whole dword only adds scalar sources and modifiers
/// to the short form. `halves` has the only other ones with a rule.
fn whole(control: &SdwaControl) -> bool {
    let sources = control.sources.iter().flatten();
    matches!(
        control.destination,
        None | Some((SdwaSelect::Dword, SdwaUnused::Pad))
    ) && sources.copied().all(|part| part == SdwaSelect::Dword)
}

/// The source and result modifiers, from whichever form has them.
fn modifiers(instruction: &gfx10::Instruction) -> Result<Control, Error> {
    if let Some(control) = halves(instruction) {
        return Ok(control);
    }
    let (output, clamp) = match &instruction.control {
        gfx10::Control::None => (0, false),
        gfx10::Control::Output { output, clamp } => (*output, *clamp),
        gfx10::Control::Sdwa(control) if whole(control) => (control.output, control.clamp),
        gfx10::Control::Sdwa(_) => {
            let reason = "a byte or word of a register has no rule";
            return Err(refuse(instruction, FIELD_SDWA, reason));
        }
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

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let key = (instruction.operation.class, instruction.operation.number);
    let same = SAME
        .iter()
        .chain(&SAME_MORE)
        .find(|row| (row.0, row.1) == key)
        .map(|row| row.2);
    let own = OWN.contains(&key)
        || OWN_MORE.contains(&key)
        || instruction.operation.writes_only_exec()
        || key == ("vopc", ownc::V_CMP_CLASS_F32);
    let mut lowered = match same.or_else(|| same_compare(instruction.operation)) {
        Some(opcode) => record(instruction, Class::Vop, opcode)?,
        None if own => own_record(instruction)?,
        None => return Err(no_rule(instruction)),
    };
    lowered.control = modifiers(instruction)?;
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
