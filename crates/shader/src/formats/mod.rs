mod gfx10;
mod gfx7;
mod memory;
mod operand;
mod reader;
mod scalar;
mod vector;

use crate::constants::opcodes::sopp::S_ENDPGM;
use crate::constants::{DWORD_BYTES, FIELD_CLASS, FIELD_PADDING};
use crate::model::{Class, Error, Generation, Instruction};

use reader::Reader;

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
}

/// What differs between console generations: how a word is classified and how its opcode number
/// maps onto the canonical (gfx7) numbering.
pub(crate) struct Dialect {
    pub generation: Generation,
    pub classify: fn(u32) -> Option<Encoding>,
    pub canonical: fn(Encoding, u16) -> Option<u16>,
    pub wide_buffer_opcode: bool,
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
        }
    }
}

impl Dialect {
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

fn dialect(generation: Generation) -> &'static Dialect {
    match generation {
        Generation::Gfx7 => &gfx7::DIALECT,
        Generation::Gfx10 => &gfx10::DIALECT,
    }
}

/// Decodes one instruction at the reader's position.
fn decode_one(reader: &mut Reader<'_>, dialect: &Dialect) -> Result<Instruction, Error> {
    let offset = reader.offset();
    let word = reader.word()?;
    let encoding = (dialect.classify)(word).ok_or_else(|| {
        Error::decode(
            dialect.generation,
            offset,
            FIELD_CLASS,
            format!("word 0x{word:08x} matches no instruction class"),
        )
    })?;
    let mut instruction = match encoding {
        Encoding::Sop2
        | Encoding::Sopk
        | Encoding::Sop1
        | Encoding::Sopc
        | Encoding::Sopp
        | Encoding::Smrd => scalar::decode(reader, dialect, encoding, word, offset)?,
        Encoding::Vop2 | Encoding::Vop1 | Encoding::Vopc | Encoding::Vop3 | Encoding::Vintrp => {
            vector::decode(reader, dialect, encoding, word, offset)?
        }
        _ => memory::decode(reader, dialect, encoding, word, offset)?,
    };
    instruction.dwords = u8::try_from((reader.offset() - offset) / DWORD_BYTES).map_err(|_| {
        Error::decode(
            dialect.generation,
            offset,
            FIELD_CLASS,
            "instruction length",
        )
    })?;
    Ok(instruction)
}

/// Decodes every instruction in `code`, whatever follows `s_endpgm`. The census uses this.
pub(crate) fn decode_all(generation: Generation, code: &[u8]) -> Result<Vec<Instruction>, Error> {
    let dialect = dialect(generation);
    let mut reader = Reader::new(code, generation);
    let mut instructions = Vec::new();
    while reader.offset() < code.len() {
        instructions.push(decode_one(&mut reader, dialect)?);
    }
    Ok(instructions)
}

/// Decodes one program: instructions up to and including `s_endpgm`, with nothing after it.
pub(crate) fn decode_program(
    generation: Generation,
    code: &[u8],
) -> Result<Vec<Instruction>, Error> {
    let dialect = dialect(generation);
    let mut reader = Reader::new(code, generation);
    let mut instructions = Vec::new();
    while reader.offset() < code.len() {
        let instruction = decode_one(&mut reader, dialect)?;
        let ended = instruction.class == Class::Sopp && instruction.opcode == S_ENDPGM;
        instructions.push(instruction);
        if ended {
            break;
        }
    }
    if reader.offset() != code.len() {
        return Err(Error::decode(
            generation,
            reader.offset(),
            FIELD_PADDING,
            format!(
                "unexpected {} trailing bytes after s_endpgm",
                code.len() - reader.offset()
            ),
        ));
    }
    Ok(instructions)
}
