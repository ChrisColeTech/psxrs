use super::{no_rule, record, refuse};
use crate::constants::gfx10::{EXPORT_DEPTH, EXPORT_NULL};
use crate::constants::{EXPORT_PARAMETER_FIRST, EXPORT_POSITION_FIRST, FIELD_EXPORT};
use crate::model::gfx10::{self, ExportTarget};
use crate::model::{Class, Control, Error, ExportControl, Instruction};

/// A colour, position 0 or 1, or a parameter. What a colour export's registers hold depends on the
/// program's colour format, which the translator reads.
pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let gfx10::Control::Export {
        target,
        enable,
        compressed,
        done,
        valid_mask,
    } = instruction.control
    else {
        return Err(no_rule(instruction));
    };
    let target = match target {
        ExportTarget::Color(number) => number,
        // The translator reads what they take from the program's registers
        // (`translate/gfx10/depth_export.rs`).
        ExportTarget::Depth => EXPORT_DEPTH,
        ExportTarget::Null => EXPORT_NULL,
        // The translator checks what the second one holds.
        ExportTarget::Position(number @ (0 | 1)) => EXPORT_POSITION_FIRST + number,
        ExportTarget::Parameter(number) => EXPORT_PARAMETER_FIRST + number,
        ExportTarget::Position(number) => {
            let reason = format!("position export {number} has no rule");
            return Err(refuse(instruction, FIELD_EXPORT, reason));
        }
        ExportTarget::Primitive => {
            let reason = "a primitive export outside the prologue has no rule";
            return Err(refuse(instruction, FIELD_EXPORT, reason));
        }
    };
    let mut lowered = record(instruction, Class::Exp, instruction.opcode)?;
    lowered.control = Control::Export(ExportControl {
        enable,
        target,
        compressed,
        done,
        valid_mask,
    });
    Ok(lowered)
}
