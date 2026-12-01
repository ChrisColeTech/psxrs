//! `s_swappc_b64`: the call into the fetch shader the title generated for the draw. It returns
//! with each attribute of its table in registers; those become vertex input locations, and
//! the draw's vertex input state supplies the data and its format.

use super::Translator;
use crate::constants::FIELD_FETCH;
use crate::model::{Error, Instruction, Operand, ShaderStage, ValueKind};

impl Translator<'_> {
    pub(super) fn call_fetch(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let binary = self.binary;
        if binary.stage != ShaderStage::Vertex {
            let reason = "a fetch-shader call outside a vertex program";
            return Err(self.error(instruction, FIELD_FETCH, reason));
        }
        if binary.registers.fetch.is_empty() {
            let reason = "the fetch shader's attribute table was not supplied";
            return Err(self.error(instruction, FIELD_FETCH, reason));
        }
        for (index, fetched) in binary.registers.fetch.iter().enumerate() {
            let attribute = u8::try_from(index)
                .map_err(|_| self.error(instruction, FIELD_FETCH, "more than 255 attributes"))?;
            for channel in 0..fetched.components {
                let value = self.word(ValueKind::VertexInput { attribute, channel })?;
                let register = Operand::Vgpr(fetched.register.wrapping_add(channel));
                self.write(instruction, register, value)?;
            }
        }
        Ok(())
    }
}
