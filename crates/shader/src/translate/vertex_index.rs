//! gfx7's v1 and v2 at entry: the instance index divided by the draw's step rate, 0 without
//! one (gfx7 ISA; reference-matched: shadPS4
//! `shader_recompiler/frontend/translate/translate.cpp:139-161`). v3 is the plain instance
//! index (`VERTEX_INSTANCE_REGISTER`, `registers.rs`).

use super::Slot;
use crate::constants::FIELD_REGISTER;
use crate::model::{
    BinaryOp, Error, Generation, Input, Instruction, Operand, ShaderStage, ValueId, ValueKind,
};
use crate::translate::Translator;

impl Translator<'_> {
    /// The value `operand` holds if it is v1 or v2, kept in the register for later reads.
    pub(in crate::translate) fn step_register(
        &mut self,
        operand: Operand,
    ) -> Result<Option<ValueId>, Error> {
        let Operand::Vgpr(register) = operand else {
            return Ok(None);
        };
        let vertex =
            self.binary.generation == Generation::Gfx7 && self.binary.stage == ShaderStage::Vertex;
        let place = match (vertex, register) {
            (true, 1) => 0,
            (true, 2) => 1,
            _ => return Ok(None),
        };
        let rate = self.binary.registers.vertex_step_rates[place];
        let value = match rate {
            0 => self.constant(0)?,
            rate => {
                let instance = self.word(ValueKind::Input(Input::InstanceId))?;
                let rate = self.constant(rate)?;
                self.binary(BinaryOp::UnsignedDivide, instance, rate)?
            }
        };
        if let Some(slot) = self.registers.slot(operand) {
            *slot = Slot::Value(value);
        }
        Ok(Some(value))
    }

    /// A register nothing has written: v1/v2's step-rate index, or the refusal by name.
    pub(in crate::translate) fn undefined_read(
        &mut self,
        instruction: &Instruction,
        operand: Operand,
    ) -> Result<ValueId, Error> {
        if let Some(value) = self.step_register(operand)? {
            return Ok(value);
        }
        let reason = format!("reads {operand:?}, which nothing has written");
        Err(self.error(instruction, FIELD_REGISTER, reason))
    }
}
