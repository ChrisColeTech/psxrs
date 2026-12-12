use super::vector_tables::{BINARY, MULTIPLY_ADD, OUTPUT_SCALE, Term, UNARY};
use super::{Translator, cube, vector_carry, vector_composite, vector_wide};
use crate::constants::opcodes::vop;
use crate::constants::{FIELD_MODIFIERS, SIGN_BIT, VOP_COMPARE_END};
use crate::model::{BinaryOp, Control, Error, Instruction, UnaryOp, ValueId, ValueKind};

impl Translator<'_> {
    pub(super) fn binary(
        &mut self,
        op: BinaryOp,
        left: ValueId,
        right: ValueId,
    ) -> Result<ValueId, Error> {
        self.word(ValueKind::Binary { op, left, right })
    }

    pub(super) fn unary(&mut self, op: UnaryOp, value: ValueId) -> Result<ValueId, Error> {
        self.word(ValueKind::Unary { op, value })
    }

    /// Reads source `index`, applying the VOP3 absolute-value and negate bits when `float`.
    pub(super) fn source(
        &mut self,
        instruction: &Instruction,
        index: usize,
        float: bool,
    ) -> Result<ValueId, Error> {
        let mut value = self.read(instruction, instruction.sources[index])?;
        let Control::Modifiers {
            absolute, negate, ..
        } = instruction.control
        else {
            return Ok(value);
        };
        let (absolute, negate) = (absolute & (1 << index) != 0, negate & (1 << index) != 0);
        if !float && (absolute || negate) {
            let reason = "source modifiers on an integer operation";
            return Err(self.error(instruction, FIELD_MODIFIERS, reason));
        }
        if absolute {
            let mask = self.constant(!SIGN_BIT)?;
            value = self.binary(BinaryOp::And, value, mask)?;
        }
        if negate {
            let sign = self.constant(SIGN_BIT)?;
            value = self.binary(BinaryOp::Xor, value, sign)?;
        }
        Ok(value)
    }

    /// Applies the VOP3 result modifiers: the output multiplier, then the clamp to 0..1.
    pub(super) fn modified(
        &mut self,
        instruction: &Instruction,
        float: bool,
        mut value: ValueId,
    ) -> Result<ValueId, Error> {
        let Control::Modifiers { clamp, output, .. } = instruction.control else {
            return Ok(value);
        };
        if !float && (clamp || output != 0) {
            let reason = "clamp or output modifier on an integer operation";
            return Err(self.error(instruction, FIELD_MODIFIERS, reason));
        }
        if let Some(scale) = usize::from(output)
            .checked_sub(1)
            .and_then(|i| OUTPUT_SCALE.get(i))
        {
            let scale = self.constant(scale.to_bits())?;
            value = self.binary(BinaryOp::FloatMultiply, value, scale)?;
        }
        if clamp {
            value = self.unary(UnaryOp::Saturate, value)?;
        }
        Ok(value)
    }

    fn term(&mut self, instruction: &Instruction, term: Term) -> Result<ValueId, Error> {
        match term {
            Term::Source(index) => self.source(instruction, index, true),
            Term::Destination => self.read(instruction, instruction.destination),
        }
    }

    pub(super) fn vector(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let opcode = instruction.opcode;
        if opcode < VOP_COMPARE_END {
            return self.compare(instruction);
        }
        if opcode == vop::V_CNDMASK_B32 {
            return self.conditional_move(instruction);
        }
        match opcode {
            vop::V_READFIRSTLANE_B32 => return self.first_lane(&scalar_written(instruction)),
            // One lane of a VGPR, as gfx10's (`gfx10/lane_slots.rs`).
            vop::V_READLANE_B32 => return self.read_lane(&scalar_written(instruction)),
            vop::V_WRITELANE_B32 => return self.write_lane(instruction),
            _ => {}
        }
        if opcode == vop::V_MBCNT_LO_U32_B32 || opcode == vop::V_MBCNT_HI_U32_B32 {
            // Over a `ds_append` result, this only adds the lane's place, which the module's
            // own atomic already counts (`translate/gds.rs`): the mask is not read.
            let add = self.source(instruction, 1, false)?;
            if self.program.appends.contains(&add) {
                return self.write(instruction, instruction.destination, add);
            }
            let mask = self.source(instruction, 0, false)?;
            let high = opcode == vop::V_MBCNT_HI_U32_B32;
            let result = self.lanes_below(instruction, high, mask, add)?;
            return self.write(instruction, instruction.destination, result);
        }
        if let Some(float) = vector_composite::result_is_float(opcode) {
            let result = self.composite(instruction)?;
            let result = self.modified(instruction, float, result)?;
            return self.write(instruction, instruction.destination, result);
        }
        if vector_carry::has_translation(opcode) {
            return self.carry(instruction);
        }
        if vector_wide::has_translation(opcode) || vector_wide::double(opcode).is_some() {
            return self.wide(instruction);
        }
        if cube::has_translation(opcode) {
            let result = self.cube(instruction)?;
            let result = self.modified(instruction, true, result)?;
            if opcode == vop::V_CUBEID_F32 {
                self.faces.insert(result);
            }
            return self.write(instruction, instruction.destination, result);
        }
        let (result, float) = if let Some((_, op, reversed)) =
            BINARY.iter().find(|row| row.0 == opcode)
        {
            let first = self.source(instruction, 0, op.is_float())?;
            let second = self.source(instruction, 1, op.is_float())?;
            let (left, right) = if *reversed {
                (second, first)
            } else {
                (first, second)
            };
            // A lane of the pixel quad minus another one is a derivative, not a subtraction.
            let difference = match op {
                BinaryOp::FloatSubtract => self.quad_difference(left, right)?,
                _ => None,
            };
            match difference {
                Some(difference) => (difference, true),
                None => (self.binary(*op, left, right)?, op.is_float()),
            }
        } else if let Some((_, op)) = UNARY.iter().find(|row| row.0 == opcode) {
            let value = self.source(instruction, 0, op.takes_float())?;
            (self.unary(*op, value)?, op.gives_float())
        } else if let Some((_, terms, legacy)) = MULTIPLY_ADD.iter().find(|row| row.0 == opcode) {
            // Multiply, round, then add: the hardware does not fuse these.
            let first = self.term(instruction, terms[0])?;
            let second = self.term(instruction, terms[1])?;
            let third = self.term(instruction, terms[2])?;
            let multiply = if *legacy {
                BinaryOp::LegacyMultiply
            } else {
                BinaryOp::FloatMultiply
            };
            let product = self.binary(multiply, first, second)?;
            (self.binary(BinaryOp::FloatAdd, product, third)?, true)
        } else if opcode == vop::V_CVT_FLR_I32_F32 {
            // Floor, then a saturating convert; NaN gives the largest integer of its sign.
            let x = self.source(instruction, 0, true)?;
            (self.floor_to_signed(x)?, false)
        } else if opcode == vop::V_MOV_B32 {
            // The long form's absolute-value and negate bits act on the moved word's sign bit.
            (self.source(instruction, 0, true)?, false)
        } else {
            return Err(self.untranslated(instruction));
        };
        let result = self.modified(instruction, float, result)?;
        self.write(instruction, instruction.destination, result)
    }
}

/// `v_readfirstlane_b32` writes a scalar register, which the gfx7 decoder leaves as the VDST
/// field's number (`Operand::Vgpr`, as the wave model reads it: `wave/emit/lanes.rs`); gfx10's
/// decoder names the scalar register already.
fn scalar_written(instruction: &Instruction) -> Instruction {
    use crate::constants::wave::{REG_EXEC_HI, REG_EXEC_LO, REG_M0, REG_VCC_HI, REG_VCC_LO};
    use crate::model::Operand;
    let mut scalar = *instruction;
    if let Operand::Vgpr(number) = instruction.destination {
        scalar.destination = match u32::from(number) {
            REG_VCC_LO => Operand::VccLo,
            REG_VCC_HI => Operand::VccHi,
            REG_EXEC_LO => Operand::ExecLo,
            REG_EXEC_HI => Operand::ExecHi,
            REG_M0 => Operand::M0,
            _ => Operand::Sgpr(number),
        };
    }
    scalar
}
