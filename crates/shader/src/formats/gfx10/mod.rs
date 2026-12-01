//! The gfx10 decoder. It accepts the opcodes and forms in `data/gfx10_opcodes.tsv`, each
//! compared with LLVM, and refuses everything else by name and word offset.

mod image;
mod lower;
mod memory;
mod operand;
mod scalar;
mod sdwa;
mod vector;
mod vop3;

use super::reader::Reader;
use crate::constants::gfx10::{FIELD_RESERVED, NO_FETCH_SHADER};
use crate::constants::gfx10_opcodes::OPERATIONS;
use crate::constants::{DWORD_BYTES, FIELD_CLASS, FIELD_FETCH};
use crate::model::gfx10::{Control, Encoding, Instruction, Operation, WaveSize};
use crate::model::{self, Error, Generation};

/// Where an instruction starts and what its masks are: what every refusal and width needs.
#[derive(Clone, Copy)]
struct Site {
    offset: usize,
    wave: WaveSize,
}

impl Site {
    /// A refusal at this instruction. The text gives its dword offset; the error has its byte.
    fn refuse(self, field: &'static str, reason: impl std::fmt::Display) -> Error {
        let word = self.offset / DWORD_BYTES;
        let text = format!("{reason} (word 0x{word:x})");
        Error::decode(Generation::Gfx10, self.offset, field, text)
    }

    /// Refuses an instruction that sets bits this layout keeps clear.
    fn clear(self, word: u32, mask: u32, part: &str) -> Result<(), Error> {
        if word & mask == 0 {
            return Ok(());
        }
        let set = word & mask;
        Err(self.refuse(FIELD_RESERVED, format!("{part} sets bits 0x{set:08x}")))
    }

    fn operation(self, encoding: Encoding, raw: u32) -> Result<&'static Operation, Error> {
        find(encoding, raw).ok_or_else(|| self.unsupported(encoding, raw))
    }

    fn unsupported(self, encoding: Encoding, raw: u32) -> Error {
        let (_, field) = table_class(encoding);
        self.refuse(field, format!("unsupported opcode 0x{raw:x}"))
    }

    fn instruction(
        self,
        encoding: Encoding,
        opcode: u32,
        operation: &'static Operation,
    ) -> Instruction {
        Instruction {
            offset: self.offset,
            dwords: 1,
            encoding,
            opcode: opcode as u16,
            operation,
            destination: None,
            carry: None,
            sources: Vec::new(),
            control: Control::None,
        }
    }
}

fn table_class(encoding: Encoding) -> (&'static str, &'static str) {
    match encoding {
        Encoding::Sop2 => ("sop2", "SOP2 opcode"),
        Encoding::Sop1 => ("sop1", "SOP1 opcode"),
        Encoding::Sopc => ("sopc", "SOPC opcode"),
        Encoding::Sopp => ("sopp", "SOPP opcode"),
        Encoding::Smem => ("smem", "SMEM opcode"),
        Encoding::Vop1 => ("vop1", "VOP1 opcode"),
        Encoding::Vop2 => ("vop2", "VOP2 opcode"),
        Encoding::Vopc => ("vopc", "VOPC opcode"),
        Encoding::Vop3 => ("vop3", "VOP3 opcode"),
        Encoding::Vintrp => ("vintrp", "VINTRP opcode"),
        Encoding::Mubuf => ("mubuf", "MUBUF opcode"),
        Encoding::Mimg => ("mimg", "MIMG opcode"),
        Encoding::Exp => ("exp", "EXP opcode"),
    }
}

/// The table's row for a number in an encoding's own numbering.
fn find(encoding: Encoding, raw: u32) -> Option<&'static Operation> {
    let (class, _) = table_class(encoding);
    OPERATIONS
        .iter()
        .find(|row| row.class == class && u32::from(row.number) == raw)
}

/// The class prefixes, longest first. The error names a class this decoder does not read.
fn classify(word: u32) -> Result<Encoding, &'static str> {
    match word >> 23 {
        0x17d => return Ok(Encoding::Sop1),
        0x17e => return Ok(Encoding::Sopc),
        0x17f => return Ok(Encoding::Sopp),
        _ => {}
    }
    if word >> 28 == 0xb {
        return Err("SOPK");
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
        0x33 => Err("VOP3P"),
        0x35 => Ok(Encoding::Vop3),
        0x36 => Err("DS"),
        0x37 => Err("FLAT"),
        0x38 => Ok(Encoding::Mubuf),
        0x3a => Err("MTBUF"),
        0x3c => Ok(Encoding::Mimg),
        0x3d => Ok(Encoding::Smem),
        0x3e => Ok(Encoding::Exp),
        _ => Err("an unassigned prefix"),
    }
}

fn decode_one(reader: &mut Reader<'_>, wave: WaveSize) -> Result<Instruction, Error> {
    let offset = reader.offset();
    let site = Site { offset, wave };
    let word = reader.word()?;
    let encoding = classify(word)
        .map_err(|class| site.refuse(FIELD_CLASS, format!("{class} (0x{word:08x}) is not read")))?;
    let mut instruction = match encoding {
        Encoding::Sop2 | Encoding::Sop1 | Encoding::Sopc | Encoding::Sopp | Encoding::Smem => {
            scalar::decode(reader, site, encoding, word)?
        }
        Encoding::Vop1 | Encoding::Vop2 | Encoding::Vopc | Encoding::Vintrp => {
            vector::decode(reader, site, encoding, word)?
        }
        Encoding::Vop3 => vop3::decode(reader, site, word)?,
        Encoding::Mubuf | Encoding::Exp => memory::decode(reader, site, encoding, word)?,
        Encoding::Mimg => image::decode(reader, site, word)?,
    };
    // No form read here is longer than three dwords.
    instruction.dwords = ((reader.offset() - offset) / DWORD_BYTES) as u8;
    Ok(instruction)
}

/// Decodes every instruction in `code`, whatever follows `s_endpgm`.
pub(crate) fn decode_all(wave: WaveSize, code: &[u8]) -> Result<Vec<Instruction>, Error> {
    let mut reader = Reader::new(code, Generation::Gfx10);
    let mut instructions = Vec::new();
    while reader.offset() < code.len() {
        instructions.push(decode_one(&mut reader, wave)?);
    }
    Ok(instructions)
}

/// Decodes one instruction and lowers it to the record the translator takes. The translator
/// only follows 64-lane waves.
pub(super) fn decode_lowered(reader: &mut Reader<'_>) -> Result<model::Instruction, Error> {
    lower::lower(&decode_one(reader, WaveSize::Wave64)?)
}

pub(super) fn no_fetch_shader() -> Error {
    Error::decode(Generation::Gfx10, 0, FIELD_FETCH, NO_FETCH_SHADER)
}
