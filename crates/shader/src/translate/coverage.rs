use super::vector_tables;
use crate::constants::opcodes::{mimg, mubuf, sop1, sopp, vintrp};
use crate::model::{Class, Instruction};

/// Whether the translator has a rule for this instruction's opcode. A rule can still refuse a
/// particular use (a flag, an operand, a resource it cannot identify).
pub(crate) fn has_translation(instruction: &Instruction) -> bool {
    let opcode = instruction.opcode;
    match instruction.class {
        Class::Vop => vector_tables::has_translation(opcode),
        Class::Sopp => [
            sopp::S_ENDPGM,
            sopp::S_NOP,
            sopp::S_WAITCNT,
            sopp::S_TTRACEDATA,
        ]
        .contains(&opcode),
        Class::Sop1 => opcode == sop1::S_MOV_B32,
        Class::Vintrp => [vintrp::V_INTERP_P1_F32, vintrp::V_INTERP_P2_F32].contains(&opcode),
        Class::Mubuf => opcode == mubuf::BUFFER_STORE_DWORD,
        Class::Mimg => opcode == mimg::IMAGE_SAMPLE,
        Class::Exp => true,
        _ => false,
    }
}
