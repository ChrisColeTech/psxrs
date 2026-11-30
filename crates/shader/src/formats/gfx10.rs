use super::{Dialect, Encoding, gfx7};
use crate::constants::VOP2_BASE;
use crate::constants::opcodes::{mubuf, sopp, vop};
use crate::model::Generation;

pub(super) const DIALECT: Dialect = Dialect {
    generation: Generation::Gfx10,
    classify,
    canonical,
    wide_buffer_opcode: true,
};

/// RDNA2 keeps the gfx7 prefixes for the classes verified so far. SMRD does not exist there
/// (SMEM replaced it), so its prefix is not an instruction.
fn classify(word: u32) -> Option<Encoding> {
    gfx7::classify(word).filter(|encoding| *encoding != Encoding::Smrd)
}

/// RDNA2 opcode numbers that have been checked against known machine code, mapped onto the
/// canonical numbers. Everything else is refused until the PS5 lane verifies it.
fn canonical(encoding: Encoding, raw: u16) -> Option<u16> {
    let verified = match encoding {
        Encoding::Vop2 => raw + VOP2_BASE == vop::V_LSHLREV_B32,
        Encoding::Mubuf => raw == mubuf::BUFFER_STORE_DWORD,
        Encoding::Sopp => raw == sopp::S_ENDPGM,
        _ => false,
    };
    verified.then_some(raw)
}
