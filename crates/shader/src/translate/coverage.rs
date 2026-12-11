use super::{buffers, descriptors, image_forms, quad, scalar_tables, vector_tables};
use crate::constants::SOPP_BRANCHES;
use crate::constants::opcodes::{sopp, vintrp};
use crate::formats::typed_load_components;
use crate::model::{Class, Instruction};

/// Whether the translator has a rule for this instruction's opcode. A rule can still refuse a
/// particular use (a flag, an operand, a resource it cannot identify).
pub(crate) fn has_translation(instruction: &Instruction) -> bool {
    let opcode = instruction.opcode;
    match instruction.class {
        Class::Vop => vector_tables::has_translation(opcode),
        // A branch has a rule; a backward one is still refused.
        Class::Sopp => {
            [
                sopp::S_ENDPGM,
                sopp::S_NOP,
                sopp::S_WAITCNT,
                sopp::S_TTRACEDATA,
            ]
            .contains(&opcode)
                || SOPP_BRANCHES.contains(&opcode)
        }
        Class::Sop1 | Class::Sop2 | Class::Sopk | Class::Sopc => {
            scalar_tables::has_translation(instruction.class, opcode)
        }
        Class::Vintrp => [
            vintrp::V_INTERP_P1_F32,
            vintrp::V_INTERP_P2_F32,
            vintrp::V_INTERP_MOV_F32,
        ]
        .contains(&opcode),
        Class::Smrd => descriptors::has_translation(opcode),
        Class::Mtbuf => typed_load_components(instruction.class, opcode).is_some(),
        Class::Mubuf => buffers::has_translation(opcode),
        Class::Mimg => image_forms::has_translation(opcode),
        Class::Exp => true,
        Class::Ds => quad::has_translation(opcode) || super::gfx10::shared_rows::has_rule(opcode),
        // Only an operation with a rule is given this class.
        Class::Gfx10 => true,
        _ => false,
    }
}
