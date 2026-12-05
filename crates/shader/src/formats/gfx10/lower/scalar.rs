use super::{no_rule, own_record, record};
use crate::constants::gfx10_opcodes::{sop1 as own1, sop2 as own2, sopc as ownc, sopp as ownp};
use crate::constants::opcodes::{sop1, sop2, sopc, sopp};
use crate::model::gfx10::{self, Encoding};
use crate::model::{Class, Control, Error, Instruction};

/// The same operation on gfx7, SCC included. Every one names its 64-bit operands by their low
/// register, and with 64 lanes a mask is 64 bits on both.
const SAME: [(Encoding, u16, Class, u16); 29] = [
    (
        Encoding::Sop2,
        own2::S_SUB_I32,
        Class::Sop2,
        sop2::S_SUB_I32,
    ),
    (
        Encoding::Sop2,
        own2::S_XOR_B32,
        Class::Sop2,
        sop2::S_XOR_B32,
    ),
    (
        Encoding::Sop2,
        own2::S_LSHR_B32,
        Class::Sop2,
        sop2::S_LSHR_B32,
    ),
    (
        Encoding::Sop2,
        own2::S_MUL_I32,
        Class::Sop2,
        sop2::S_MUL_I32,
    ),
    (Encoding::Sop2, own2::S_OR_B64, Class::Sop2, sop2::S_OR_B64),
    (
        Encoding::Sopc,
        ownc::S_CMP_LG_U32,
        Class::Sopc,
        sopc::S_CMP_LG_U32,
    ),
    (
        Encoding::Sopc,
        ownc::S_CMP_LT_U32,
        Class::Sopc,
        sopc::S_CMP_LT_U32,
    ),
    (
        Encoding::Sopp,
        ownp::S_CBRANCH_SCC0,
        Class::Sopp,
        sopp::S_CBRANCH_SCC0,
    ),
    (
        Encoding::Sop2,
        own2::S_ADD_I32,
        Class::Sop2,
        sop2::S_ADD_I32,
    ),
    (
        Encoding::Sop2,
        own2::S_AND_B32,
        Class::Sop2,
        sop2::S_AND_B32,
    ),
    (Encoding::Sop2, own2::S_OR_B32, Class::Sop2, sop2::S_OR_B32),
    (
        Encoding::Sop2,
        own2::S_LSHL_B32,
        Class::Sop2,
        sop2::S_LSHL_B32,
    ),
    (
        Encoding::Sop2,
        own2::S_CSELECT_B32,
        Class::Sop2,
        sop2::S_CSELECT_B32,
    ),
    (
        Encoding::Sop2,
        own2::S_CSELECT_B64,
        Class::Sop2,
        sop2::S_CSELECT_B64,
    ),
    (
        Encoding::Sop2,
        own2::S_AND_B64,
        Class::Sop2,
        sop2::S_AND_B64,
    ),
    (
        Encoding::Sop2,
        own2::S_ANDN2_B64,
        Class::Sop2,
        sop2::S_ANDN2_B64,
    ),
    (
        Encoding::Sop1,
        own1::S_MOV_B32,
        Class::Sop1,
        sop1::S_MOV_B32,
    ),
    (
        Encoding::Sop1,
        own1::S_MOV_B64,
        Class::Sop1,
        sop1::S_MOV_B64,
    ),
    (
        Encoding::Sop1,
        own1::S_WQM_B64,
        Class::Sop1,
        sop1::S_WQM_B64,
    ),
    (
        Encoding::Sop1,
        own1::S_AND_SAVEEXEC_B64,
        Class::Sop1,
        sop1::S_AND_SAVEEXEC_B64,
    ),
    (
        Encoding::Sopc,
        ownc::S_CMP_LT_I32,
        Class::Sopc,
        sopc::S_CMP_LT_I32,
    ),
    (
        Encoding::Sopc,
        ownc::S_CMP_EQ_U32,
        Class::Sopc,
        sopc::S_CMP_EQ_U32,
    ),
    (Encoding::Sopp, ownp::S_NOP, Class::Sopp, sopp::S_NOP),
    (Encoding::Sopp, ownp::S_ENDPGM, Class::Sopp, sopp::S_ENDPGM),
    // A branch counts dwords from the next instruction, signed, on both.
    (Encoding::Sopp, ownp::S_BRANCH, Class::Sopp, sopp::S_BRANCH),
    (
        Encoding::Sopp,
        ownp::S_CBRANCH_SCC1,
        Class::Sopp,
        sopp::S_CBRANCH_SCC1,
    ),
    (
        Encoding::Sopp,
        ownp::S_CBRANCH_VCCZ,
        Class::Sopp,
        sopp::S_CBRANCH_VCCZ,
    ),
    (
        Encoding::Sopp,
        ownp::S_CBRANCH_EXECZ,
        Class::Sopp,
        sopp::S_CBRANCH_EXECZ,
    ),
    // An instruction cache hint, which gfx7 does not have. It computes nothing.
    (
        Encoding::Sopp,
        ownp::S_INST_PREFETCH,
        Class::Sopp,
        sopp::S_NOP,
    ),
];

/// Operations gfx7 has no rule for. Adding one there would change what its programs give.
const OWN: [(Encoding, u16); 5] = [
    (Encoding::Sop2, own2::S_MUL_HI_U32),
    (Encoding::Sop2, own2::S_BFE_U32),
    (Encoding::Sop2, own2::S_BFE_U64),
    (Encoding::Sop2, own2::S_LSHL_B64),
    (Encoding::Sop2, own2::S_LSHL4_ADD_U32),
];

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let key = (instruction.encoding, instruction.opcode);
    // gfx10 keeps the wait counters in other bits. One lane has nothing to wait for.
    if key == (Encoding::Sopp, ownp::S_WAITCNT) {
        return record(instruction, Class::Sopp, sopp::S_WAITCNT);
    }
    if OWN.contains(&key) {
        return own_record(instruction);
    }
    let (_, _, class, opcode) = SAME
        .iter()
        .find(|row| (row.0, row.1) == key)
        .ok_or_else(|| no_rule(instruction))?;
    let mut lowered = record(instruction, *class, *opcode)?;
    if let gfx10::Control::Immediate(value) = instruction.control {
        lowered.control = Control::Immediate(value);
    }
    Ok(lowered)
}
