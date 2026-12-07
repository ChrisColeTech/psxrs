//! `ds_cmpst_rtn_b32` on the group's shared memory: every thread writes its number to its own
//! dword, compares it with its number plus 7 on odd threads (so only even threads swap) and
//! stores what the instruction found and what the dword holds afterwards. `llvm-mc
//! -mcpu=gfx1013` assembled the words. Used by `shader gfx10_shared_swap` and, on the device,
//! `gpu gfx10_shared_swap`.

use shader::gfx10::WaveSize;
use shader::{
    DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage, disassemble_gfx10,
};

use super::wave::Wave;

pub const GROUP: u32 = 64;
/// Four user words, group x, and LDS_SIZE 1: 512 bytes.
pub const RESOURCES: u32 = 1 << 15 | 0x88;
pub const SHARED_BYTES: usize = 512;
pub const NEW: u32 = 0x100;
pub const WORDS: [u32; 21] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0xd834_0000, // ds_write_b32 v1, v0
    0x0000_0001,
    0x3604_0081, // v_and_b32 v2, 1, v0
    0x1604_0487, // v_mul_u32_u24 v2, 7, v2
    0x4a04_0102, // v_add_nc_u32 v2, v2, v0
    0x4a06_00ff, // v_add_nc_u32 v3, 0x100, v0
    0x0000_0100,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xd8c0_0000, // ds_cmpst_rtn_b32 v4, v1, v2, v3
    0x0403_0201,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xd8d8_0000, // ds_read_b32 v5, v1
    0x0500_0001,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0x340c_0083, // v_lshlrev_b32 v6, 3, v0
    0xe070_1000, // buffer_store_dword v4, v6, s[0:3], 0 offen
    0x8000_0406,
    0xe070_1004, // buffer_store_dword v5, v6, s[0:3], 0 offen offset:4
    0x8000_0506,
    0xbf81_0000, // s_endpgm
];

pub fn binary(resources: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [GROUP, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, resources);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: WORDS.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// What the console stores: two dwords a thread, what the instruction found and then what
/// the dword holds, from the 64-lane interpreter.
pub fn expected() -> Vec<u32> {
    let code: Vec<u8> = WORDS.iter().flat_map(|word| word.to_le_bytes()).collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(&[0; 4]);
    wave.shared = vec![0; SHARED_BYTES];
    wave.run(&decoded);
    let dwords = 2 * GROUP as usize;
    assert_eq!(wave.stored.len(), dwords);
    (0..dwords)
        .map(|index| wave.stored[&(4 * index as u32)])
        .collect()
}
