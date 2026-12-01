use super::{Dialect, Encoding};
use crate::model::Generation;

pub(super) const DIALECT: Dialect = Dialect {
    generation: Generation::Gfx7,
    classify,
    canonical,
    wide_buffer_opcode: false,
};

/// The class prefixes, longest first: the nine-bit scalar prefixes sit inside SOPK's four bits,
/// which sit inside SOP2's two.
pub(super) fn classify(word: u32) -> Option<Encoding> {
    match word >> 23 {
        0x17d => return Some(Encoding::Sop1),
        0x17e => return Some(Encoding::Sopc),
        0x17f => return Some(Encoding::Sopp),
        _ => {}
    }
    if word >> 28 == 0xb {
        return Some(Encoding::Sopk);
    }
    if word >> 30 == 0b10 {
        return Some(Encoding::Sop2);
    }
    if word >> 27 == 0x18 {
        return Some(Encoding::Smrd);
    }
    if word >> 31 == 0 {
        return Some(match word >> 25 {
            0x3f => Encoding::Vop1,
            0x3e => Encoding::Vopc,
            _ => Encoding::Vop2,
        });
    }
    match word >> 26 {
        0x34 => Some(Encoding::Vop3),
        0x32 => Some(Encoding::Vintrp),
        0x33 => Some(Encoding::Extended),
        0x36 => Some(Encoding::Ds),
        0x38 => Some(Encoding::Mubuf),
        0x3a => Some(Encoding::Mtbuf),
        0x3c => Some(Encoding::Mimg),
        0x3e => Some(Encoding::Exp),
        _ => None,
    }
}

/// gfx7 numbers are the canonical ones.
fn canonical(_encoding: Encoding, raw: u16) -> Option<u16> {
    Some(raw)
}
