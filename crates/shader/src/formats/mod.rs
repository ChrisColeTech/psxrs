pub(crate) mod agc;
mod container;
pub(crate) mod contraction_switch;
mod dialect;
pub(crate) mod draw_dump;
mod fetch;
pub(crate) mod gfx10;
mod gfx7;
mod memory;
mod operand;
mod reader;
mod scalar;
mod vector;

use crate::constants::opcodes::sopp::S_ENDPGM;
use crate::constants::{
    DWORD_BYTES, EXTENDED_PAYLOAD_MASK, FIELD_CLASS, FIELD_PADDING, SOPP_BRANCHES, WAVE32_LANES,
};
use crate::model::gfx10::WaveSize;
use crate::model::{Class, Control, Error, Generation, Instruction, Operand, ShaderBinary};

pub(crate) use container::find_programs;
pub(crate) use dialect::{Dialect, Encoding};
pub(crate) use fetch::{has_dispatch_rule, parse_fetch_shader, typed_load_components};
use reader::Reader;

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
        // Only the length is known: the instruction keeps its payload bits and second dword.
        Encoding::Extended => {
            let mut instruction = scalar::blank(offset, Class::Extended, 0);
            instruction.sources[0] = Operand::Constant(word & EXTENDED_PAYLOAD_MASK);
            instruction.sources[1] = Operand::Tagged(reader.word()?);
            instruction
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

/// The next instruction as a canonical record, from the generation's own decoder.
fn next(reader: &mut Reader<'_>, generation: Generation) -> Result<Instruction, Error> {
    match generation {
        Generation::Gfx7 => decode_one(reader, &gfx7::DIALECT),
        Generation::Gfx10 => gfx10::decode_lowered(reader),
    }
}

/// Where a branch instruction goes: the byte after it plus its signed dword displacement.
/// `None` for anything that is not a branch, or a target before the start of the code.
pub(crate) fn branch_target(instruction: &Instruction) -> Option<usize> {
    let Control::Immediate(displacement) = instruction.control else {
        return None;
    };
    if instruction.class != Class::Sopp || !SOPP_BRANCHES.contains(&instruction.opcode) {
        return None;
    }
    let bytes = isize::from(displacement.cast_signed()) * DWORD_BYTES as isize;
    (instruction.offset + DWORD_BYTES).checked_add_signed(bytes)
}

/// Decodes every instruction in `code`, whatever follows `s_endpgm`.
pub(crate) fn decode_all(generation: Generation, code: &[u8]) -> Result<Vec<Instruction>, Error> {
    let mut reader = Reader::new(code, generation);
    let mut instructions = Vec::new();
    while reader.offset() < code.len() {
        instructions.push(next(&mut reader, generation)?);
    }
    Ok(instructions)
}

/// Decodes one program from the start of `code` and returns it with its length in bytes. The
/// program ends at the first `s_endpgm` that no earlier branch jumps past; bytes after it are
/// not instructions.
pub(crate) fn decode_extent(
    generation: Generation,
    code: &[u8],
) -> Result<(Vec<Instruction>, usize), Error> {
    let mut reader = Reader::new(code, generation);
    let mut instructions = Vec::new();
    let mut furthest = 0;
    while reader.offset() < code.len() {
        let instruction = next(&mut reader, generation)?;
        if let Some(target) = branch_target(&instruction) {
            furthest = furthest.max(target);
        }
        let ended = instruction.class == Class::Sopp
            && instruction.opcode == S_ENDPGM
            && instruction.offset >= furthest;
        instructions.push(instruction);
        if ended {
            break;
        }
    }
    Ok((instructions, reader.offset()))
}

/// Decodes one program that must fill its code exactly, apart from gfx10's padding.
pub(crate) fn decode_program(binary: &ShaderBinary) -> Result<Vec<Instruction>, Error> {
    let (generation, code) = (binary.generation, binary.code.as_slice());
    if generation == Generation::Gfx10 {
        let wave = match binary.registers.wave_size {
            WAVE32_LANES => WaveSize::Wave32,
            _ => WaveSize::Wave64,
        };
        return gfx10::decode_program(binary.stage, wave, code);
    }
    let (instructions, end) = decode_extent(generation, code)?;
    if end != code.len() {
        return Err(Error::decode(
            generation,
            end,
            FIELD_PADDING,
            format!(
                "unexpected {} trailing bytes after s_endpgm",
                code.len() - end
            ),
        ));
    }
    Ok(instructions)
}
