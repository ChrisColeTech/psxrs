use super::Translator;
use crate::constants::{
    EXPORT_PARAMETER_FIRST, EXPORT_PARAMETER_LAST, EXPORT_POSITION_FIRST, EXPORT_POSITION_LAST,
    EXPORT_RENDER_TARGET_LAST, FIELD_EXPORT, FIELD_FLAGS,
};
use crate::model::{
    BinaryOp, Control, Error, ExportTarget, Instruction, Operation, UnaryOp, ValueId, ValueKind,
};

fn target(number: u8) -> Option<ExportTarget> {
    Some(match number {
        0..=EXPORT_RENDER_TARGET_LAST => ExportTarget::RenderTarget(number),
        EXPORT_POSITION_FIRST..=EXPORT_POSITION_LAST => {
            ExportTarget::Position(number - EXPORT_POSITION_FIRST)
        }
        EXPORT_PARAMETER_FIRST..=EXPORT_PARAMETER_LAST => {
            ExportTarget::Parameter(number - EXPORT_PARAMETER_FIRST)
        }
        _ => return None,
    })
}

impl Translator<'_> {
    /// A compressed export carries four 16-bit floats in two registers, each written by
    /// `v_cvt_pkrtz_f16_f32`. The channel value is the packed float as the target receives
    /// it: the original float after its trip through 16 bits.
    fn compressed(
        &mut self,
        instruction: &Instruction,
        enable: u8,
    ) -> Result<[Option<ValueId>; 4], Error> {
        let mut values = [None; 4];
        for pair in 0..2 {
            if enable & (0b11 << (2 * pair)) == 0 {
                continue;
            }
            let packed = self.read(instruction, instruction.sources[pair])?;
            let kind = self.program.value(packed)?.kind.clone();
            let ValueKind::Binary {
                op: BinaryOp::PackHalf,
                left,
                right,
            } = kind
            else {
                let reason = "a compressed source was not written by v_cvt_pkrtz_f16_f32";
                return Err(self.error(instruction, FIELD_EXPORT, reason));
            };
            // Either enable bit of a pair turns on the whole register, both halves.
            for (half, float) in [left, right].into_iter().enumerate() {
                values[2 * pair + half] = Some(self.unary(UnaryOp::QuantizeHalf, float)?);
            }
        }
        Ok(values)
    }

    pub(super) fn export(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Export(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        let target = target(control.target).ok_or_else(|| {
            let reason = format!("target {} is not translated", control.target);
            self.error(instruction, FIELD_EXPORT, reason)
        })?;
        let values = if control.compressed {
            if !matches!(target, ExportTarget::RenderTarget(_)) {
                let reason = "a compressed export to something other than a render target";
                return Err(self.error(instruction, FIELD_FLAGS, reason));
            }
            self.compressed(instruction, control.enable)?
        } else {
            let mut values = [None; 4];
            for (index, value) in values.iter_mut().enumerate() {
                if control.enable & (1 << index) != 0 {
                    *value = Some(self.read(instruction, instruction.sources[index])?);
                }
            }
            values
        };
        self.program
            .block
            .push(Operation::Export { target, values });
        Ok(())
    }
}
