use super::Translator;
use crate::constants::{
    EXPORT_PARAMETER_FIRST, EXPORT_PARAMETER_LAST, EXPORT_POSITION_FIRST, EXPORT_POSITION_LAST,
    EXPORT_RENDER_TARGET_LAST, FIELD_EXPORT, FIELD_FLAGS,
};
use crate::model::{Control, Error, ExportTarget, Instruction, Operation};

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
    pub(super) fn export(&mut self, instruction: &Instruction) -> Result<(), Error> {
        let Control::Export(control) = instruction.control else {
            return Err(self.untranslated(instruction));
        };
        if control.compressed {
            let reason = "compressed exports are not translated";
            return Err(self.error(instruction, FIELD_FLAGS, reason));
        }
        let target = target(control.target).ok_or_else(|| {
            let reason = format!("target {} is not translated", control.target);
            self.error(instruction, FIELD_EXPORT, reason)
        })?;
        let mut values = [None; 4];
        for (index, value) in values.iter_mut().enumerate() {
            if control.enable & (1 << index) != 0 {
                *value = Some(self.read(instruction, instruction.sources[index])?);
            }
        }
        self.program
            .block
            .push(Operation::Export { target, values });
        Ok(())
    }
}
