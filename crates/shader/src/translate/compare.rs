//! Vector compares and the select they feed.

use super::Translator;
use crate::constants::opcodes::vop;
use crate::constants::{
    COMPARE_GROUP_SHIFT, COMPARE_INTEGER_MASKS, COMPARE_MASK_BITS, VOP_COMPARE_END,
};
use crate::model::{Control, Domain, Error, Instruction, Operand, ValueId, ValueKind, ValueType};

/// What a compare opcode does: how it reads its words, which outcomes are true, and whether it
/// also ANDs the result into EXEC (`v_cmpx_*`). The opcode number is a group (bits 4 and up)
/// and the outcome mask (bits 0-3).
pub(super) fn decode(opcode: u16) -> Option<(Domain, u8, bool)> {
    if opcode >= VOP_COMPARE_END {
        return None;
    }
    let mask = (opcode & COMPARE_MASK_BITS) as u8;
    let (domain, exec) = match opcode >> COMPARE_GROUP_SHIFT {
        0 => (Domain::Float, false),
        1 => (Domain::Float, true),
        8 => (Domain::Signed, false),
        9 => (Domain::Signed, true),
        12 => (Domain::Unsigned, false),
        13 => (Domain::Unsigned, true),
        _ => return None,
    };
    // The integer groups have eight outcomes; number 8 of group 8 is `v_cmp_class_f32`.
    (domain == Domain::Float || mask < COMPARE_INTEGER_MASKS).then_some((domain, mask, exec))
}

impl Translator<'_> {
    pub(super) fn compare_values(
        &mut self,
        domain: Domain,
        mask: u8,
        left: ValueId,
        right: ValueId,
    ) -> Result<ValueId, Error> {
        let kind = ValueKind::Compare {
            domain,
            mask,
            left,
            right,
        };
        self.program.add_value(ValueType::Bool, kind)
    }

    /// `v_cmp_*`: the destination mask gets the outcome for an active lane and 0 for an
    /// inactive one. `v_cmpx_*` also clears the lane from EXEC when the outcome is false.
    pub(super) fn compare(&mut self, instruction: &Instruction) -> Result<(), Error> {
        // The float class test is its own compare (`gfx10/classes.rs`); the integer groups
        // have no outcome 8.
        if instruction.opcode == vop::V_CMP_CLASS_F32 {
            return self.class_compare(instruction, false);
        }
        if instruction.opcode == vop::V_CMPX_CLASS_F32 {
            return self.class_compare(instruction, true);
        }
        let Some((domain, mask, exec)) = decode(instruction.opcode) else {
            return Err(self.untranslated(instruction));
        };
        let float = domain == Domain::Float;
        let left = self.source(instruction, 0, float)?;
        let right = self.source(instruction, 1, float)?;
        let outcome = self.compare_values(domain, mask, left, right)?;
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        self.write_mask(instruction, instruction.destination, result)?;
        if exec {
            self.write_mask(instruction, Operand::ExecLo, result)?;
        }
        Ok(())
    }

    /// gfx10's `v_cmpx_*`, which writes EXEC and no mask register. The outcomes are numbered
    /// as on gfx7.
    pub(super) fn compare_exec(
        &mut self,
        instruction: &Instruction,
        opcode: u16,
    ) -> Result<(), Error> {
        let Some((domain, mask, true)) = decode(opcode) else {
            return self.more_operation(instruction, ("vopc", opcode));
        };
        let float = domain == Domain::Float;
        let left = self.source(instruction, 0, float)?;
        let right = self.source(instruction, 1, float)?;
        let outcome = self.compare_values(domain, mask, left, right)?;
        let lane = self.exec(instruction)?;
        let result = self.and(lane, outcome)?;
        self.write_mask(instruction, Operand::ExecLo, result)
    }

    /// `v_cndmask_b32`: source 1 where the mask is set, source 0 elsewhere. The short form
    /// reads VCC; the long form names its mask register as the third source.
    pub(super) fn conditional_move(&mut self, instruction: &Instruction) -> Result<(), Error> {
        if instruction.opcode != vop::V_CNDMASK_B32 {
            return Err(self.untranslated(instruction));
        }
        let selector = match instruction.control {
            Control::Modifiers { .. } => instruction.sources[2],
            _ => Operand::VccLo,
        };
        let condition = self.mask(instruction, selector)?;
        // The long form's absolute-value and negate bits act on the sign bit of either
        // source, whatever the words mean.
        let if_false = self.source(instruction, 0, true)?;
        let if_true = self.source(instruction, 1, true)?;
        let value = self.select(condition, if_true, if_false)?;
        self.write(instruction, instruction.destination, value)
    }
}
