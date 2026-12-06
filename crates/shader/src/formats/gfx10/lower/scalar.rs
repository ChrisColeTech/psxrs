use super::{no_rule, own_record, record};
use crate::constants::gfx10_opcodes::{
    sop1 as own1, sop2 as own2, sopc as ownc, sopk as ownk, sopp as ownp,
};
use crate::constants::opcodes::{sop1, sop2, sopc, sopk, sopp};
use crate::model::gfx10::{self, Encoding};
use crate::model::{Class, Control, Error, Instruction};

// The same operation on gfx7, SCC included, by class: (gfx10 number, gfx7 number). Every one
// names its 64-bit operands by their low register, and with 64 lanes a mask is 64 bits on both.

const SOP2: [(u16, u16); 22] = [
    (own2::S_ADD_U32, sop2::S_ADD_U32),
    (own2::S_SUB_U32, sop2::S_SUB_U32),
    (own2::S_ADD_I32, sop2::S_ADD_I32),
    (own2::S_SUB_I32, sop2::S_SUB_I32),
    (own2::S_ADDC_U32, sop2::S_ADDC_U32),
    (own2::S_CSELECT_B32, sop2::S_CSELECT_B32),
    (own2::S_CSELECT_B64, sop2::S_CSELECT_B64),
    (own2::S_AND_B32, sop2::S_AND_B32),
    (own2::S_AND_B64, sop2::S_AND_B64),
    (own2::S_OR_B32, sop2::S_OR_B32),
    (own2::S_OR_B64, sop2::S_OR_B64),
    (own2::S_XOR_B32, sop2::S_XOR_B32),
    (own2::S_XOR_B64, sop2::S_XOR_B64),
    (own2::S_ANDN2_B64, sop2::S_ANDN2_B64),
    (own2::S_ORN2_B64, sop2::S_ORN2_B64),
    (own2::S_NAND_B64, sop2::S_NAND_B64),
    (own2::S_NOR_B64, sop2::S_NOR_B64),
    (own2::S_LSHL_B32, sop2::S_LSHL_B32),
    (own2::S_LSHR_B32, sop2::S_LSHR_B32),
    (own2::S_ASHR_I32, sop2::S_ASHR_I32),
    (own2::S_MUL_I32, sop2::S_MUL_I32),
    // ((1 << S0) - 1) << S1 on both; neither writes SCC.
    (own2::S_BFM_B32, sop2::S_BFM_B32),
];

const SOP1: [(u16, u16); 6] = [
    (own1::S_MOV_B32, sop1::S_MOV_B32),
    (own1::S_MOV_B64, sop1::S_MOV_B64),
    (own1::S_NOT_B64, sop1::S_NOT_B64),
    (own1::S_WQM_B64, sop1::S_WQM_B64),
    (own1::S_BREV_B32, sop1::S_BREV_B32),
    (own1::S_AND_SAVEEXEC_B64, sop1::S_AND_SAVEEXEC_B64),
];

const SOPC: [(u16, u16); 12] = [
    (ownc::S_CMP_EQ_I32, sopc::S_CMP_EQ_I32),
    (ownc::S_CMP_LG_I32, sopc::S_CMP_LG_I32),
    (ownc::S_CMP_GT_I32, sopc::S_CMP_GT_I32),
    (ownc::S_CMP_GE_I32, sopc::S_CMP_GE_I32),
    (ownc::S_CMP_LT_I32, sopc::S_CMP_LT_I32),
    (ownc::S_CMP_LE_I32, sopc::S_CMP_LE_I32),
    (ownc::S_CMP_EQ_U32, sopc::S_CMP_EQ_U32),
    (ownc::S_CMP_LG_U32, sopc::S_CMP_LG_U32),
    (ownc::S_CMP_GT_U32, sopc::S_CMP_GT_U32),
    (ownc::S_CMP_GE_U32, sopc::S_CMP_GE_U32),
    (ownc::S_CMP_LT_U32, sopc::S_CMP_LT_U32),
    (ownc::S_CMP_LE_U32, sopc::S_CMP_LE_U32),
];

const SOPP: [(u16, u16); 9] = [
    (ownp::S_NOP, sopp::S_NOP),
    (ownp::S_ENDPGM, sopp::S_ENDPGM),
    // A branch counts dwords from the next instruction, signed, on both.
    (ownp::S_BRANCH, sopp::S_BRANCH),
    (ownp::S_CBRANCH_SCC0, sopp::S_CBRANCH_SCC0),
    (ownp::S_CBRANCH_SCC1, sopp::S_CBRANCH_SCC1),
    (ownp::S_CBRANCH_VCCZ, sopp::S_CBRANCH_VCCZ),
    (ownp::S_CBRANCH_VCCNZ, sopp::S_CBRANCH_VCCNZ),
    (ownp::S_CBRANCH_EXECZ, sopp::S_CBRANCH_EXECZ),
    (ownp::S_CBRANCH_EXECNZ, sopp::S_CBRANCH_EXECNZ),
];

const CONDITIONAL_DEBUG: [(Encoding, u16); 4] = [
    (Encoding::Sopp, ownp::S_CBRANCH_CDBGSYS),
    (Encoding::Sopp, ownp::S_CBRANCH_CDBGUSER),
    (Encoding::Sopp, ownp::S_CBRANCH_CDBGSYS_OR_USER),
    (Encoding::Sopp, ownp::S_CBRANCH_CDBGSYS_AND_USER),
];

/// SOPK: the immediate is sign-extended by the translator.
const SOPK: [(u16, u16); 3] = [
    (ownk::S_MOVK_I32, sopk::S_MOVK_I32),
    (ownk::S_ADDK_I32, sopk::S_ADDK_I32),
    (ownk::S_MULK_I32, sopk::S_MULK_I32),
];

/// Operations gfx7 has no rule for, by class. Adding one there would change what its
/// programs give. The 32-bit logic and `saveexec` forms are also a wave32 program's masks.
#[rustfmt::skip]
const OWN: [(Encoding, &[u16]); 5] = [
    (Encoding::Sopp, &[ownp::S_BARRIER]),
    (Encoding::Sop2, &[
        own2::S_SUBB_U32, own2::S_MIN_I32, own2::S_MIN_U32, own2::S_MAX_I32, own2::S_MAX_U32,
        own2::S_ANDN2_B32, own2::S_ORN2_B32, own2::S_NAND_B32, own2::S_NOR_B32,
        own2::S_XNOR_B32, own2::S_XNOR_B64, own2::S_LSHL_B64, own2::S_BFM_B64,
        own2::S_BFE_U32, own2::S_BFE_I32, own2::S_BFE_U64, own2::S_ABSDIFF_I32,
        own2::S_LSHL1_ADD_U32, own2::S_LSHL2_ADD_U32, own2::S_LSHL3_ADD_U32,
        own2::S_LSHL4_ADD_U32, own2::S_PACK_LL_B32_B16, own2::S_PACK_LH_B32_B16,
        own2::S_PACK_HH_B32_B16, own2::S_MUL_HI_U32, own2::S_MUL_HI_I32,
    ]),
    (Encoding::Sop1, &[
        own1::S_CMOV_B32, own1::S_CMOV_B64, own1::S_NOT_B32, own1::S_BCNT1_I32_B32,
        own1::S_FF1_I32_B32, own1::S_FLBIT_I32_B32, own1::S_SEXT_I32_I8, own1::S_SEXT_I32_I16,
        own1::S_BITSET0_B32, own1::S_BITSET1_B32, own1::S_ABS_I32,
        own1::S_OR_SAVEEXEC_B64, own1::S_XOR_SAVEEXEC_B64, own1::S_ANDN2_SAVEEXEC_B64,
        own1::S_ORN2_SAVEEXEC_B64, own1::S_NAND_SAVEEXEC_B64, own1::S_NOR_SAVEEXEC_B64,
        own1::S_XNOR_SAVEEXEC_B64, own1::S_ANDN1_SAVEEXEC_B64, own1::S_ORN1_SAVEEXEC_B64,
        own1::S_ANDN1_WREXEC_B64, own1::S_ANDN2_WREXEC_B64,
        own1::S_AND_SAVEEXEC_B32, own1::S_OR_SAVEEXEC_B32, own1::S_XOR_SAVEEXEC_B32,
        own1::S_ANDN2_SAVEEXEC_B32, own1::S_ORN2_SAVEEXEC_B32, own1::S_NAND_SAVEEXEC_B32,
        own1::S_NOR_SAVEEXEC_B32, own1::S_XNOR_SAVEEXEC_B32, own1::S_ANDN1_SAVEEXEC_B32,
        own1::S_ORN1_SAVEEXEC_B32, own1::S_ANDN1_WREXEC_B32, own1::S_ANDN2_WREXEC_B32,
        own1::S_WQM_B32, own1::S_QUADMASK_B32, own1::S_QUADMASK_B64, own1::S_GETPC_B64,
        own1::S_FF1_I32_B64, own1::S_SWAPPC_B64,
    ]),
    (Encoding::Sopc, &[
        ownc::S_BITCMP0_B32, ownc::S_BITCMP1_B32, ownc::S_CMP_EQ_U64, ownc::S_CMP_LG_U64,
    ]),
    (Encoding::Sopk, &[
        ownk::S_CMPK_EQ_I32, ownk::S_CMPK_LG_I32, ownk::S_CMPK_GT_I32, ownk::S_CMPK_GE_I32,
        ownk::S_CMPK_LT_I32, ownk::S_CMPK_LE_I32, ownk::S_CMPK_EQ_U32, ownk::S_CMPK_LG_U32,
        ownk::S_CMPK_GT_U32, ownk::S_CMPK_GE_U32, ownk::S_CMPK_LT_U32, ownk::S_CMPK_LE_U32,
    ]),
];

fn own(key: (Encoding, u16)) -> bool {
    OWN.iter()
        .any(|(encoding, numbers)| *encoding == key.0 && numbers.contains(&key.1))
}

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

/// The waits on one counter, which name a register to add to their count.
const WAITS: [u16; 4] = [
    ownk::S_WAITCNT_VSCNT,
    ownk::S_WAITCNT_VMCNT,
    ownk::S_WAITCNT_EXPCNT,
    ownk::S_WAITCNT_LGKMCNT,
];

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let key = (instruction.encoding, instruction.opcode);
    // gfx10 keeps the wait counters in other bits. One lane has nothing to wait for.
    if key == (Encoding::Sopp, ownp::S_WAITCNT) {
        return record(instruction, Class::Sopp, sopp::S_WAITCNT);
    }
    // Nor for one counter: a module orders its shared memory itself (`translate/shared.rs`),
    // and a load after a store has its own rule. The register only adds to the count.
    if instruction.encoding == Encoding::Sopk && WAITS.contains(&instruction.opcode) {
        let wait = gfx10::Instruction {
            destination: None,
            ..instruction.clone()
        };
        return record(&wait, Class::Sopp, sopp::S_WAITCNT);
    }
    // An instruction cache hint, which gfx7 does not have. It computes nothing.
    // The branches on the debugger's conditional bits, which are clear outside a debugger:
    // never taken (rps5e `translate/mod.rs:973`, AnyPS5 `ScalarInstructions.cpp:491`).
    if key == (Encoding::Sopp, ownp::S_INST_PREFETCH) || CONDITIONAL_DEBUG.contains(&key) {
        return record(instruction, Class::Sopp, sopp::S_NOP);
    }
    if own(key) {
        let mut lowered = own_record(instruction)?;
        if let gfx10::Control::Immediate(value) = instruction.control {
            lowered.control = Control::Immediate(value);
        }
        return Ok(lowered);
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
