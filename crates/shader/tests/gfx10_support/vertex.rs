//! Short vertex programs with formatted loads, after the toolkit's primitive prologue. Their
//! user data starts at s8. `llvm-mc -mcpu=gfx1013` assembled the words.

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::world::ANY_BITS;

const PROLOGUE: [u32; 16] = [
    0xbfa0_0001,
    0x93eb_ff03,
    0x0008_0008,
    0x8700_ff03,
    0x0000_00ff,
    0x8f6a_8c6b,
    0x887c_6a00,
    0xbf80_0000,
    0xbf90_0009,
    0x81ea_6bc0,
    0x90fe_6ac1,
    0xf800_0941,
    0x0000_0000,
    0x81ea_00c0,
    0xbf8c_ff0f,
    0x90fe_6ac1,
];
/// The prologue's length in words.
pub const FIRST_WORD: usize = PROLOGUE.len();

/// buffer_load_format_xyzw v[0:3], v5, s[8:11], s12 idxen, then the same with `offset:5`, and
/// again with the instance index, v8.
pub const SIMPLE_LOAD: [u32; 2] = [0xe00c_2000, 0x0c02_0005];
pub const OFFSET_LOAD: [u32; 2] = [0xe00c_2005, 0x0c02_0005];
pub const INSTANCE_LOAD: [u32; 2] = [0xe00c_2000, 0x0c02_0008];
/// exp pos0, v0, v1, v2, v3 done; s_endpgm
pub const EXPORT: [u32; 3] = [0xf800_08cf, 0x0302_0100, 0xbf81_0000];

pub fn binary(parts: &[&[u32]], user_data: usize) -> ShaderBinary {
    let words = PROLOGUE.iter().chain(parts.iter().copied().flatten());
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Vertex,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::graphics(vec![0; user_data], 0),
    }
}

/// A V# at an address that is not a whole dword. `word` is its last word, which decides the
/// shape.
pub fn descriptor(stride: u32, records: u32, word: u32) -> [u32; 4] {
    let high = (ANY_BITS >> 32) as u32 | stride << 16;
    [0x1003, high, records, word]
}
