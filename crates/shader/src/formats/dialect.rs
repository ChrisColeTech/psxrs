use super::{gfx7, gfx10};
use crate::model::{Error, Generation};

/// The bit layouts an instruction word can have. The vector ALU layouts all decode to
/// `Class::Vop`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Encoding {
    Sop2,
    Sopk,
    Sop1,
    Sopc,
    Sopp,
    Smrd,
    Vop2,
    Vop1,
    Vopc,
    Vop3,
    Vintrp,
    Ds,
    Mubuf,
    Mtbuf,
    Mimg,
    Exp,
    /// Prefix 110011: two dwords, in no public table. One compute program in the dumps has it.
    Extended,
}

impl Encoding {
    fn opcode_field(self) -> &'static str {
        match self {
            Self::Sop2 => "SOP2 opcode",
            Self::Sopk => "SOPK opcode",
            Self::Sop1 => "SOP1 opcode",
            Self::Sopc => "SOPC opcode",
            Self::Sopp => "SOPP opcode",
            Self::Smrd => "SMRD opcode",
            Self::Vop2 => "VOP2 opcode",
            Self::Vop1 => "VOP1 opcode",
            Self::Vopc => "VOPC opcode",
            Self::Vop3 => "VOP3 opcode",
            Self::Vintrp => "VINTRP opcode",
            Self::Ds => "DS opcode",
            Self::Mubuf => "MUBUF opcode",
            Self::Mtbuf => "MTBUF opcode",
            Self::Mimg => "MIMG opcode",
            Self::Exp => "EXP opcode",
            Self::Extended => "extended opcode",
        }
    }
}

/// What differs between console generations: how a word is classified and how its opcode number
/// maps onto the canonical (gfx7) numbering.
pub(crate) struct Dialect {
    pub generation: Generation,
    pub classify: fn(u32) -> Option<Encoding>,
    pub canonical: fn(Encoding, u16) -> Option<u16>,
    pub wide_buffer_opcode: bool,
}

impl Dialect {
    pub fn of(generation: Generation) -> &'static Self {
        match generation {
            Generation::Gfx7 => &gfx7::DIALECT,
            Generation::Gfx10 => &gfx10::DIALECT,
        }
    }

    /// The canonical opcode number for `raw` as read from an instruction at `offset`.
    pub fn opcode(&self, encoding: Encoding, raw: u32, offset: usize) -> Result<u16, Error> {
        u16::try_from(raw)
            .ok()
            .and_then(|raw| (self.canonical)(encoding, raw))
            .ok_or_else(|| {
                Error::decode(
                    self.generation,
                    offset,
                    encoding.opcode_field(),
                    format!("unsupported opcode 0x{raw:x}"),
                )
            })
    }
}
