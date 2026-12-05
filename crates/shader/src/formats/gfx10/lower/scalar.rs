use super::{no_rule, own_record, record};
use crate::constants::gfx10_opcodes::{
    sop1 as own1, sop2 as own2, sopc as ownc, sopk as ownk, sopp as ownp,
};
use crate::constants::opcodes::{sop1, sop2, sopc, sopk, sopp};
use crate::model::gfx10::{self, Encoding};
use crate::model::{Class, Control, Error, Instruction};

// The same operation on gfx7, SCC included, by class: (gfx10 number, gfx7 number). Every one
// names its 64-bit operands by their low register, and with 64 lanes a mask is 64 bits on both.

const SOP2: [(u16, u16); 14] = [
    (own2::S_ADD_I32, sop2::S_ADD_I32),
    (own2::S_SUB_I32, sop2::S_SUB_I32),
    (own2::S_CSELECT_B32, sop2::S_CSELECT_B32),
    (own2::S_CSELECT_B64, sop2::S_CSELECT_B64),
    (own2::S_AND_B32, sop2::S_AND_B32),
    (own2::S_AND_B64, sop2::S_AND_B64),
    (own2::S_OR_B32, sop2::S_OR_B32),
    (own2::S_OR_B64, sop2::S_OR_B64),
    (own2::S_XOR_B32, sop2::S_XOR_B32),
    (own2::S_ANDN2_B64, sop2::S_ANDN2_B64),
    (own2::S_LSHL_B32, sop2::S_LSHL_B32),
    (own2::S_LSHR_B32, sop2::S_LSHR_B32),
    (own2::S_MUL_I32, sop2::S_MUL_I32),
    // ((1 << S0) - 1) << S1 on both; neither writes SCC.
    (own2::S_BFM_B32, sop2::S_BFM_B32),
];

const SOP1: [(u16, u16); 4] = [
    (own1::S_MOV_B32, sop1::S_MOV_B32),
    (own1::S_MOV_B64, sop1::S_MOV_B64),
    (own1::S_WQM_B64, sop1::S_WQM_B64),
    (own1::S_AND_SAVEEXEC_B64, sop1::S_AND_SAVEEXEC_B64),
];

const SOPC: [(u16, u16); 4] = [
    (ownc::S_CMP_LG_U32, sopc::S_CMP_LG_U32),
    (ownc::S_CMP_LT_U32, sopc::S_CMP_LT_U32),
    (ownc::S_CMP_LT_I32, sopc::S_CMP_LT_I32),
    (ownc::S_CMP_EQ_U32, sopc::S_CMP_EQ_U32),
];

const SOPP: [(u16, u16); 7] = [
    (ownp::S_NOP, sopp::S_NOP),
    (ownp::S_ENDPGM, sopp::S_ENDPGM),
    // A branch counts dwords from the next instruction, signed, on both.
    (ownp::S_BRANCH, sopp::S_BRANCH),
    (ownp::S_CBRANCH_SCC0, sopp::S_CBRANCH_SCC0),
    (ownp::S_CBRANCH_SCC1, sopp::S_CBRANCH_SCC1),
    (ownp::S_CBRANCH_VCCZ, sopp::S_CBRANCH_VCCZ),
    (ownp::S_CBRANCH_EXECZ, sopp::S_CBRANCH_EXECZ),
];

/// SOPK: the immediate is sign-extended by the translator.
const SOPK: [(u16, u16); 3] = [
    (ownk::S_MOVK_I32, sopk::S_MOVK_I32),
    (ownk::S_ADDK_I32, sopk::S_ADDK_I32),
    (ownk::S_MULK_I32, sopk::S_MULK_I32),
];

/// Operations gfx7 has no rule for. Adding one there would change what its programs give.
const OWN: [(Encoding, u16); 5] = [
    (Encoding::Sop2, own2::S_MUL_HI_U32),
    (Encoding::Sop2, own2::S_BFE_U32),
    (Encoding::Sop2, own2::S_BFE_U64),
    (Encoding::Sop2, own2::S_LSHL_B64),
    (Encoding::Sop2, own2::S_LSHL4_ADD_U32),
];

/// The gfx7 class and the table of operations that are the same there.
fn same(encoding: Encoding) -> Option<(Class, &'static [(u16, u16)])> {
    Some(match encoding {
        Encoding::Sop2 => (Class::Sop2, &SOP2),
        Encoding::Sop1 => (Class::Sop1, &SOP1),
        Encoding::Sopc => (Class::Sopc, &SOPC),
        Encoding::Sopp => (Class::Sopp, &SOPP),
        Encoding::Sopk => (Class::Sopk, &SOPK),
        _ => return None,
    })
}

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let key = (instruction.encoding, instruction.opcode);
    // gfx10 keeps the wait counters in other bits. One lane has nothing to wait for.
    if key == (Encoding::Sopp, ownp::S_WAITCNT) {
        return record(instruction, Class::Sopp, sopp::S_WAITCNT);
    }
    // An instruction cache hint, which gfx7 does not have. It computes nothing.
    if key == (Encoding::Sopp, ownp::S_INST_PREFETCH) {
        return record(instruction, Class::Sopp, sopp::S_NOP);
    }
    if OWN.contains(&key) {
        return own_record(instruction);
    }
    let (class, table) = same(instruction.encoding).ok_or_else(|| no_rule(instruction))?;
    let row = table.iter().find(|row| row.0 == instruction.opcode);
    let (_, opcode) = row.ok_or_else(|| no_rule(instruction))?;
    let mut lowered = record(instruction, class, *opcode)?;
    if let gfx10::Control::Immediate(value) = instruction.control {
        lowered.control = Control::Immediate(value);
    }
    Ok(lowered)
}
