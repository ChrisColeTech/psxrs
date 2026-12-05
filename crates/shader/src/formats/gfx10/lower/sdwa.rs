//! The parts an SDWA form reads and writes, for `translate/sdwa.rs`.

use super::refuse;
use crate::constants::gfx10::FIELD_SDWA;
use crate::model::gfx10::{self, SdwaControl, SdwaSelect, SdwaUnused};
use crate::model::{Control, Error, Sdwa, SdwaSource};

/// An SDWA form whose every select is the whole dword only adds scalar sources and modifiers
/// to the short form: a whole word has no sign to extend and no other bits to keep.
pub(super) fn whole(control: &SdwaControl) -> bool {
    let sources = control.sources.iter().flatten();
    control
        .destination
        .is_none_or(|(part, _)| part == SdwaSelect::Dword)
        && sources.copied().all(|part| part == SdwaSelect::Dword)
}

/// The parts around the operation's own `control`. A float modifier on a byte or word is
/// refused: nothing here settles which bit it flips.
pub(super) fn parts(
    instruction: &gfx10::Instruction,
    sdwa: &SdwaControl,
    control: Control,
) -> Result<Control, Error> {
    let Control::Modifiers {
        absolute, negate, ..
    } = control
    else {
        return Ok(with(sdwa, false, (0, 0)));
    };
    for (index, select) in sdwa.sources.iter().enumerate() {
        let part = select.is_some_and(|part| part != SdwaSelect::Dword);
        if part && (absolute | negate) & 1 << index != 0 {
            let reason = "a float modifier on a byte or word of a register has no rule";
            return Err(refuse(instruction, FIELD_SDWA, reason));
        }
    }
    Ok(with(sdwa, true, (absolute, negate)))
}

/// A 16-bit float operation's parts. A float modifier acts on the 16-bit float a word select
/// reads (rps5e `src_f16`); on a byte it is refused, as for every other operation.
pub(super) fn half_parts(
    instruction: &gfx10::Instruction,
    sdwa: &SdwaControl,
    absolute: u8,
    negate: u8,
) -> Result<Control, Error> {
    for (index, select) in sdwa.sources.iter().enumerate() {
        let byte = matches!(select, Some(SdwaSelect::Byte(_)));
        if byte && (absolute | negate) & 1 << index != 0 {
            let reason = "a float modifier on a byte of a register has no rule";
            return Err(refuse(instruction, FIELD_SDWA, reason));
        }
    }
    Ok(with(sdwa, true, (absolute, negate)))
}

fn with(sdwa: &SdwaControl, long: bool, (absolute, negate): (u8, u8)) -> Control {
    let source = |index: usize| SdwaSource {
        select: sdwa.sources[index].unwrap_or(SdwaSelect::Dword),
        sign: sdwa.sign[index],
    };
    let whole = (SdwaSelect::Dword, SdwaUnused::Pad);
    let (destination, unused) = sdwa.destination.unwrap_or(whole);
    Control::Sdwa(Sdwa {
        sources: [source(0), source(1)],
        destination,
        unused,
        long,
        absolute,
        negate,
        clamp: sdwa.clamp,
        output: sdwa.output,
    })
}
