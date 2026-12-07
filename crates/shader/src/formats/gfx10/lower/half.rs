//! 16-bit float operations (rows flagged `f` or `F`): the operation's own record. Outside
//! SDWA the control is `Control::Half` with the VOP3 modifiers and `op_sel`; in SDWA form it
//! is always `Control::Sdwa`, even with whole-dword selects, because an SDWA result is the
//! 16 bits extended with zeros where the other forms keep the destination's other half.

use super::{no_rule, own_record, sdwa};
use crate::model::gfx10;
use crate::model::{Control, Error, Half, Instruction};

/// Whether a row has this rule.
pub(super) fn has_rule(operation: &gfx10::Operation) -> bool {
    operation.has('f') || operation.has('F') || operation.has('G')
}

/// One bit per source with the modifier set.
fn bits(instruction: &gfx10::Instruction, set: fn(&gfx10::Operand) -> bool) -> u8 {
    let sources = instruction.sources.iter().enumerate();
    sources.fold(0, |bits, (index, source)| {
        bits | u8::from(set(source)) << index
    })
}

pub(super) fn lower(instruction: &gfx10::Instruction) -> Result<Instruction, Error> {
    let mut lowered = own_record(instruction)?;
    let (absolute, negate) = (
        bits(instruction, |s| s.absolute),
        bits(instruction, |s| s.negate),
    );
    lowered.control = match &instruction.control {
        gfx10::Control::Sdwa(control) => sdwa::half_parts(instruction, control, absolute, negate)?,
        gfx10::Control::None => Control::Half(Half {
            absolute,
            negate,
            clamp: false,
            output: 0,
            halves: 0,
        }),
        gfx10::Control::Output {
            output,
            clamp,
            halves,
        } => Control::Half(Half {
            absolute,
            negate,
            clamp: *clamp,
            output: *output,
            halves: *halves,
        }),
        _ => return Err(no_rule(instruction)),
    };
    Ok(lowered)
}
