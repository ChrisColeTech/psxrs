use super::Translator;
use crate::constants::FIELD_INTERPOLATION;
use crate::constants::opcodes::vintrp;
use crate::model::{Control, Error, Input, Instruction, Interpolation, ValueKind};

impl Translator<'_> {
    /// The interpolation mode when `instruction`'s source register holds barycentric weight
    /// `component` (0 is I, 1 is J).
    fn weight(&self, instruction: &Instruction, component: u8) -> Result<Interpolation, Error> {
        match self.current(instruction.sources[0]) {
            Some(ValueKind::Input(Input::Barycentric { mode, component: c }))
                if *c == component =>
            {
                Ok(*mode)
            }
            _ => {
                let reason = format!("source is not barycentric weight {component}");
                Err(self.error(instruction, FIELD_INTERPOLATION, reason))
            }
        }
    }

    /// `v_interp_p1_f32` then `v_interp_p2_f32` on the same register evaluate one attribute
    /// channel. The pair becomes one interpolated input; the half-way value is kept only so a
    /// `p2` can check its partner.
    pub(super) fn interpolate(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Interpolate { attribute, channel } = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let value = match instruction.opcode {
            vintrp::V_INTERP_P1_F32 => {
                let mode = self.weight(instruction, 0)?;
                self.word(ValueKind::InterpolationSetup {
                    index: attribute,
                    channel,
                    mode,
                })?
            }
            vintrp::V_INTERP_P2_F32 => {
                let mode = self.weight(instruction, 1)?;
                let setup = ValueKind::InterpolationSetup {
                    index: attribute,
                    channel,
                    mode,
                };
                if self.current(instruction.destination) != Some(&setup) {
                    let reason = "destination does not hold the matching v_interp_p1_f32 result";
                    return Err(self.error(instruction, FIELD_INTERPOLATION, reason));
                }
                self.word(ValueKind::Attribute {
                    index: attribute,
                    channel,
                    mode,
                })?
            }
            _ => return Err(self.untranslated(instruction)),
        };
        self.write(instruction, instruction.destination, value)
    }
}
