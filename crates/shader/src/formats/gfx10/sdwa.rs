use super::Site;
use super::operand::{fixed, scalar_destination};
use super::vector::{modify, result_modifiers};
use crate::constants::gfx10::{FIELD_FORM, FIELD_SDWA, VGPR_FIRST};
use crate::formats::operand::{bits, byte, flag};
use crate::model::Error;
use crate::model::gfx10::{
    Control, Encoding, Instruction, Operand, SdwaControl, SdwaSelect, SdwaUnused,
};

/// The unassigned bit of each source's byte.
const FIRST_UNREAD: u32 = 0x0040_0000;
const SECOND_UNREAD: u32 = 0x4000_0000;
/// Within a source's byte, from its select: the sign-extension bit.
const SIGN: u32 = 3;
/// The second source's byte, which VOP1 leaves clear.
const SECOND: u32 = 0xff00_0000;
/// A compare's destination field, which is clear when the compare writes VCC.
const COMPARE_DESTINATION: u32 = 0x0000_7f00;

fn select(site: Site, word: u32, shift: u32) -> Result<SdwaSelect, Error> {
    match byte(word, shift, 3) {
        part @ 0..=3 => Ok(SdwaSelect::Byte(part)),
        part @ 4..=5 => Ok(SdwaSelect::Word(part - 4)),
        6 => Ok(SdwaSelect::Dword),
        other => Err(site.refuse(FIELD_SDWA, format!("select {other} is not assigned"))),
    }
}

/// The SDWA dword: the first source, then selects and modifiers. Each source's byte ends in a
/// bit that makes its number a scalar operand's.
pub(super) fn decode(
    extra: u32,
    site: Site,
    word: u32,
    instruction: &mut Instruction,
) -> Result<(), Error> {
    let operation = instruction.operation;
    if !operation.has('s') {
        let text = format!("{} in SDWA form is not read", operation.mnemonic);
        return Err(site.refuse(FIELD_FORM, text));
    }
    let source = |number: u32, shift: u32| -> Result<(Operand, SdwaSelect), Error> {
        let scalar = flag(extra, shift + 7);
        let number = if scalar { number } else { VGPR_FIRST + number };
        let mut operand = fixed(site, number, 1)?;
        let (absolute, negate) = (flag(extra, shift + 5), flag(extra, shift + 4));
        modify(site, operation, &mut operand, absolute, negate)?;
        Ok((operand, select(site, extra, shift)?))
    };
    site.clear(extra, FIRST_UNREAD, "SDWA")?;
    let (operand, part) = source(bits(extra, 0, 8), 16)?;
    instruction.sources.push(operand);
    let mut control = SdwaControl {
        destination: None,
        sources: [Some(part), None],
        sign: [flag(extra, 16 + SIGN), false],
        output: 0,
        clamp: false,
    };
    if instruction.encoding == Encoding::Vop1 {
        site.clear(extra, SECOND, "VOP1 SDWA")?;
    } else {
        site.clear(extra, SECOND_UNREAD, "SDWA")?;
        let (operand, part) = source(bits(word, 9, 8), 24)?;
        instruction.sources.push(operand);
        control.sources[1] = Some(part);
        control.sign[1] = flag(extra, 24 + SIGN);
    }
    if instruction.encoding == Encoding::Vopc {
        // A compare has a scalar destination here in place of the result fields.
        if flag(extra, 15) {
            let mask = site.wave.dwords(operation.output);
            instruction.destination = Some(scalar_destination(site, bits(extra, 8, 7), mask)?);
        } else {
            site.clear(extra, COMPARE_DESTINATION, "SDWA compare into VCC")?;
        }
    } else {
        let unused = match bits(extra, 11, 2) {
            0 => SdwaUnused::Pad,
            1 => SdwaUnused::SignExtend,
            2 => SdwaUnused::Preserve,
            _ => return Err(site.refuse(FIELD_SDWA, "destination rule 3 is not assigned")),
        };
        control.destination = Some((select(site, extra, 8)?, unused));
        (control.output, control.clamp) = (byte(extra, 14, 2), flag(extra, 13));
        result_modifiers(site, operation, control.output, control.clamp)?;
    }
    instruction.control = Control::Sdwa(control);
    Ok(())
}
