//! Which layout a first dword has, and each layout's rows in the opcode table.

use crate::constants::gfx10_opcodes::OPERATIONS;
use crate::model::gfx10::{Encoding, Operation};

/// The table's class name for an encoding, and the field a refused opcode names.
pub(super) fn table_class(encoding: Encoding) -> (&'static str, &'static str) {
    match encoding {
        Encoding::Sop2 => ("sop2", "SOP2 opcode"),
        Encoding::Sop1 => ("sop1", "SOP1 opcode"),
        Encoding::Sopc => ("sopc", "SOPC opcode"),
        Encoding::Sopp => ("sopp", "SOPP opcode"),
        Encoding::Sopk => ("sopk", "SOPK opcode"),
        Encoding::Smem => ("smem", "SMEM opcode"),
        Encoding::Vop1 => ("vop1", "VOP1 opcode"),
        Encoding::Vop2 => ("vop2", "VOP2 opcode"),
        Encoding::Vopc => ("vopc", "VOPC opcode"),
        Encoding::Vop3 => ("vop3", "VOP3 opcode"),
        Encoding::Vop3p => ("vop3p", "VOP3P opcode"),
        Encoding::Vintrp => ("vintrp", "VINTRP opcode"),
        Encoding::Mubuf => ("mubuf", "MUBUF opcode"),
        Encoding::Mtbuf => ("mtbuf", "MTBUF opcode"),
        Encoding::Mimg => ("mimg", "MIMG opcode"),
        Encoding::Exp => ("exp", "EXP opcode"),
        Encoding::Flat => ("flat", "FLAT opcode"),
        Encoding::Ds => ("ds", "DS opcode"),
    }
}

/// The table's row for a number in an encoding's own numbering.
pub(super) fn find(encoding: Encoding, raw: u32) -> Option<&'static Operation> {
    let (class, _) = table_class(encoding);
    OPERATIONS
        .iter()
        .find(|row| row.class == class && u32::from(row.number) == raw)
}

/// The class prefixes, longest first. The error names a class this decoder does not read.
pub(super) fn classify(word: u32) -> Result<Encoding, &'static str> {
    match word >> 23 {
        0x17d => return Ok(Encoding::Sop1),
        0x17e => return Ok(Encoding::Sopc),
        0x17f => return Ok(Encoding::Sopp),
        _ => {}
    }
    if word >> 28 == 0xb {
        return Ok(Encoding::Sopk);
    }
    if word >> 30 == 0b10 {
        return Ok(Encoding::Sop2);
    }
    match (word >> 31, word >> 25) {
        (0, 0x3f) => return Ok(Encoding::Vop1),
        (0, 0x3e) => return Ok(Encoding::Vopc),
        (0, _) => return Ok(Encoding::Vop2),
        _ => {}
    }
    match word >> 26 {
        0x32 => Ok(Encoding::Vintrp),
        0x33 => Ok(Encoding::Vop3p),
        0x35 => Ok(Encoding::Vop3),
        0x36 => Ok(Encoding::Ds),
        0x37 => Ok(Encoding::Flat),
        0x38 => Ok(Encoding::Mubuf),
        0x3a => Ok(Encoding::Mtbuf),
        0x3c => Ok(Encoding::Mimg),
        0x3d => Ok(Encoding::Smem),
        0x3e => Ok(Encoding::Exp),
        _ => Err("an unassigned prefix"),
    }
}
