//! The DPP16 dword (LLVM `VOP_DPP16`, rps5e `testing.rs` `dpp`): the first source's VGPR
//! (bits 0-7), the pattern (8-16), `fi` (18), `bound_ctrl` (19), the source modifiers
//! (neg, abs of the first source at 20 and 21, of the second at 22 and 23), the bank mask
//! (24-27) and the row mask (28-31).

use super::Site;
use super::operand::vgpr;
use super::vector::modify;
use crate::constants::gfx10::{
    DPP_QUAD_LAST, DPP_RESERVED, DPP_ROW_HALF_MIRROR, DPP_ROW_MIRROR, DPP_ROW_ROR, DPP_ROW_SHARE,
    DPP_ROW_SHL, DPP_ROW_SHR, DPP_ROW_XMASK, DPP_SECOND_MODIFIERS, FIELD_DPP, FIELD_FORM,
};
use crate::formats::operand::{bits, byte, flag};
use crate::model::Error;
use crate::model::gfx10::{Control, DppControl, Encoding, Instruction};

/// Whether gfx10 assigns a pattern.
fn assigned(pattern: u16) -> bool {
    let (group, amount) = (pattern & !0xf, pattern & 0xf);
    match group {
        _ if pattern <= DPP_QUAD_LAST => true,
        DPP_ROW_SHL | DPP_ROW_SHR | DPP_ROW_ROR => amount != 0,
        DPP_ROW_SHARE | DPP_ROW_XMASK => true,
        _ => [DPP_ROW_MIRROR, DPP_ROW_HALF_MIRROR].contains(&pattern),
    }
}

pub(super) fn decode(
    extra: u32,
    site: Site,
    word: u32,
    instruction: &mut Instruction,
) -> Result<(), Error> {
    let operation = instruction.operation;
    if instruction.encoding == Encoding::Vopc {
        let text = format!("{} in DPP form is not read", operation.mnemonic);
        return Err(site.refuse(FIELD_FORM, text));
    }
    site.clear(extra, DPP_RESERVED, "DPP")?;
    let pattern = bits(extra, 8, 9) as u16;
    if !assigned(pattern) {
        let text = format!("pattern 0x{pattern:03x} is not assigned on gfx10");
        return Err(site.refuse(FIELD_DPP, text));
    }
    let mut first = vgpr(site, extra, 0, 1)?;
    modify(
        site,
        operation,
        &mut first,
        flag(extra, 21),
        flag(extra, 20),
    )?;
    instruction.sources.push(first);
    if instruction.encoding == Encoding::Vop1 {
        site.clear(extra, DPP_SECOND_MODIFIERS, "VOP1 DPP")?;
    } else {
        let mut second = vgpr(site, word, 9, 1)?;
        modify(
            site,
            operation,
            &mut second,
            flag(extra, 23),
            flag(extra, 22),
        )?;
        instruction.sources.push(second);
    }
    instruction.control = Control::Dpp(DppControl {
        pattern,
        row_mask: byte(extra, 28, 4),
        bank_mask: byte(extra, 24, 4),
        bound_zero: flag(extra, 19),
        fetch_inactive: flag(extra, 18),
    });
    Ok(())
}
