//! What libSceGnmDriver's command writers share: the PM4 type-3 header, the trailing filler they
//! end a reserved packet with, the fixed word runs of `data/gnm_sequences.tsv`, and writing
//! words into the title's command buffer.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pm4_cmds.h:27-62` (type 3 in bits 30-31,
//! the data word count less one in bits 16-29, the opcode in bits 8-15, the shader type in bit
//! 1, the predicate in bit 0), `gnmdriver/gnmdriver.cpp:92-106` (the trailing filler: a NOP
//! header covering the rest of the reservation and one zero word; the other words are left as
//! the title had them).

use crate::{Args, RegistryError};

const SEQUENCES: &str = include_str!("../data/gnm_sequences.tsv");

pub(crate) const NOP: u32 = 0x10;
pub(crate) const SET_CONTEXT_REGISTER: u32 = 0x69;
pub(crate) const SET_SHADER_REGISTER: u32 = 0x76;
/// What a writer answers when it refuses its arguments (the SDK's `int` -1).
pub(crate) const REFUSED: u64 = 0xffff_ffff;
/// The first data word of a NOP that carries a deferred context-register update: the register
/// offset is in its low 16 bits (the `sceGnmUpdate*Shader` writers).
const REGISTER_UPDATE: u32 = 0xc01e_0000;

/// A register-set packet: `values` from register `offset` of the opcode's block.
pub(crate) fn set(opcode: u32, offset: u32, values: &[u32]) -> Vec<u32> {
    let mut words = vec![header(opcode, values.len() as u32 + 1, 0), offset];
    words.extend_from_slice(values);
    words
}

/// A NOP carrying a context-register update the driver applies itself.
pub(crate) fn update(offset: u32, values: &[u32]) -> Vec<u32> {
    set(NOP, REGISTER_UPDATE | offset, values)
}

/// Reads `count` words at `address`.
pub(crate) fn read(args: &dyn Args, address: u64, count: usize) -> Result<Vec<u32>, RegistryError> {
    let mut bytes = vec![0u8; count * 4];
    args.read_memory(address, &mut bytes)?;
    let words = bytes.as_chunks::<4>().0.iter();
    Ok(words.map(|word| u32::from_le_bytes(*word)).collect())
}

/// A type-3 header for `data_words` words of data (at least one).
pub(crate) fn header(opcode: u32, data_words: u32, flags: u32) -> u32 {
    0xc000_0000 | (data_words.wrapping_sub(1) & 0x3fff) << 16 | opcode << 8 | flags
}

/// The filler that ends a reservation: a NOP of `words` words in all, its first data word zero.
pub(crate) fn filler(words: u32) -> [u32; 2] {
    [header(NOP, words - 1, 0), 0]
}

/// The words of one named sequence of the data table.
pub(crate) fn sequence(name: &'static str) -> Result<Vec<u32>, RegistryError> {
    let mut words = Vec::new();
    for line in SEQUENCES.lines().filter(|line| !line.starts_with('#')) {
        let Some((row, values)) = line.split_once('\t') else {
            continue;
        };
        if row != name {
            continue;
        }
        for value in values.split_ascii_whitespace() {
            let word = u32::from_str_radix(value, 16).map_err(|error| {
                RegistryError::new("gnm_sequences.tsv", name, error.to_string())
            })?;
            words.push(word);
        }
    }
    if words.is_empty() {
        return Err(RegistryError::new("gnm_sequences.tsv", name, "no rows"));
    }
    Ok(words)
}

/// Writes `words` at `address` in the title's command buffer.
pub(crate) fn write(args: &dyn Args, address: u64, words: &[u32]) -> Result<(), RegistryError> {
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    args.write_memory(address, &bytes)
}
