use super::Translator;
use super::access::transient;
use super::registers::Slot;
use crate::constants::FIELD_INTERPOLATION;
use crate::constants::opcodes::vintrp;
use crate::model::{Control, Error, Input, Instruction, Interpolation, Operand, ValueKind};
use crate::model::{ValueId, ValueType};

/// `v_interp_mov_f32`'s parameter for the first vertex's value, which the decoders keep in
/// the source as a register number.
const INTERP_P0: u8 = 2;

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

    /// Before a `v_interp_p1_f32` under a mask takes `register`: remembers the word it holds.
    /// The half-way value replaces the register whole (`access.rs::replaces`), and the hardware
    /// writes a VGPR only in the lanes EXEC has, so the other lanes must get the word back.
    fn keep_outside(&mut self, register: Operand) -> Result<(), Error> {
        let Operand::Vgpr(index) = register else {
            return Ok(());
        };
        self.registers.interpolating.remove(&index);
        let lane = self.lane()?;
        if self.known(lane) == Some(true) {
            return Ok(());
        }
        let held = match self.registers.slot(register).map(|slot| slot.clone()) {
            Some(Slot::Value(id)) => id,
            Some(Slot::Entry(kind)) if !transient(&kind) => self.word(kind)?,
            _ => return Ok(()),
        };
        let value = self.program.value(held)?;
        if !transient(&value.kind) && value.ty == ValueType::U32 {
            self.registers.interpolating.insert(index, held);
        }
        Ok(())
    }

    /// The pair's result for `register`: `attribute` in the lanes that run, and what
    /// `keep_outside` remembered in the others.
    fn kept_outside(&mut self, register: Operand, attribute: ValueId) -> Result<ValueId, Error> {
        let Operand::Vgpr(index) = register else {
            return Ok(attribute);
        };
        let Some(held) = self.registers.interpolating.remove(&index) else {
            return Ok(attribute);
        };
        let lane = self.lane()?;
        self.select(lane, attribute, held)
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
                self.keep_outside(instruction.destination)?;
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
                let attribute = self.word(ValueKind::Attribute {
                    index: attribute,
                    channel,
                    mode,
                })?;
                self.kept_outside(instruction.destination, attribute)?
            }
            // The source field names a parameter, not a register: P10 (0), P20 (1) or P0 (2).
            vintrp::V_INTERP_MOV_F32 => {
                if instruction.sources[0] != Operand::Vgpr(INTERP_P0) {
                    let reason = format!(
                        "{:?}: only P0 (2) is translated; P10 and P20 are differences between \
                         vertices, which no attribute has",
                        instruction.sources[0]
                    );
                    return Err(self.error(instruction, FIELD_INTERPOLATION, reason));
                }
                self.word(ValueKind::Attribute {
                    index: attribute,
                    channel,
                    mode: Interpolation::Flat,
                })?
            }
            _ => return Err(self.untranslated(instruction)),
        };
        self.write(instruction, instruction.destination, value)
    }
}
