//! A thread that loads a dword it stored: each thread stores `0x40 + number` at its own dword,
//! loads it back through the same V# (`buffer_load_dword`), and stores the loaded word plus 7
//! the next dword and the loaded word the one after (16 bytes a thread). `llvm-mc -mcpu=gfx1013` assembled the
//! words. Used by `shader gfx10_load_after_store` and, on the device, `gpu
//! gfx10_load_after_store`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// Four user words and group x.
pub const RESOURCES: u32 = 0x88;
pub const GROUP: u32 = 64;
pub const WORDS: [u32; 15] = [
    0x3402_0084, // v_lshlrev_b32 v1, 4, v0
    0x4a04_00c0, // v_add_nc_u32 v2, 64, v0
    0xe070_1000, // buffer_store_dword v2, v1, s[0:3], 0 offen
    0x8000_0201,
    0xe030_1000, // buffer_load_dword v3, v1, s[0:3], 0 offen
    0x8000_0301,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x4a08_0687, // v_add_nc_u32 v4, 7, v3
    0xe070_1004, // buffer_store_dword v4, v1, s[0:3], 0 offen offset:4
    0x8000_0401,
    0xe070_1008, // buffer_store_dword v3, v1, s[0:3], 0 offen offset:8
    0x8000_0301,
    0xbf81_0000, // s_endpgm
    0xbf9f_0000, // s_code_end
    0xbf9f_0000,
];

pub fn binary() -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [GROUP, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: WORDS.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The dwords the console leaves, by index: each thread's four dwords hold the stored word,
/// the word plus 7 and the word.
pub fn expected() -> Vec<(usize, u32)> {
    let words = |lane: u32| [(0, 0x40 + lane), (1, 0x47 + lane), (2, 0x40 + lane)];
    let place = |lane: u32, (step, word)| (4 * lane as usize + step, word);
    (0..GROUP)
        .flat_map(|lane| words(lane).map(|entry| place(lane, entry)))
        .collect()
}
