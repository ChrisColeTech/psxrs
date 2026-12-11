//! `s_bcnt1_i32_b64` of a mask in a block that one lane of each wave runs (GTA VI's compaction
//! code, program 44c73da7: the mask holds lanes outside the block). The mask is made under a
//! narrowed EXEC (`v_cmpx_lt_u32`, then `v_cmp_gt_u32`, which writes 0 for the lanes that are
//! off): thread `t` is in it when `t & 7` is above 2 and below `6 - (t >> 6)`, so a wave of 64
//! holds 24 lanes and the second 16. Lane 63 of each wave (`v_cmpx_eq_u32`, `s_cbranch_execz`)
//! stores the count in v6; the others store 0. `llvm-mc -mcpu=gfx1013
//! -mattr=-wavefrontsize32,+wavefrontsize64` assembled the words. Used by `shader gfx10_bcnt`
//! and on the device by `gpu gfx10_bcnt`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{S_ENDPGM, store};

/// Four user words, group x.
pub const RESOURCES: u32 = 0x88;
pub const GROUP: u32 = 128;

const BODY: [u32; 15] = [
    0x3604_0087, // v_and_b32 v2, 7, v0
    0x7e0c_0280, // v_mov_b32 v6, 0
    0x2c08_0086, // v_lshrrev_b32 v4, 6, v0
    0x4c0e_0886, // v_sub_nc_u32 v7, 6, v4
    0xbe8e_047e, // s_mov_b64 s[14:15], exec
    0x7da2_0482, // v_cmpx_lt_u32 2, v2
    0x7d88_0507, // v_cmp_gt_u32 vcc, v7, v2
    0xbe8a_046a, // s_mov_b64 s[10:11], vcc
    0xbefe_040e, // s_mov_b64 exec, s[14:15]
    0x3606_00bf, // v_and_b32 v3, 63, v0
    0x7da4_06bf, // v_cmpx_eq_u32 63, v3
    0xbf88_0002, // s_cbranch_execz 2
    0xbe94_100a, // s_bcnt1_i32_b64 s20, s[10:11]
    0x7e0c_0214, // v_mov_b32 v6, s20
    0xbefe_040e, // s_mov_b64 exec, s[14:15]
];
/// `v_lshlrev_b32 v17, 2, v0`: the thread's place.
const PLACE: u32 = 0x3422_0082;

pub fn words() -> Vec<u32> {
    let words = BODY.iter().chain(&[PLACE]);
    words
        .copied()
        .chain(store(0, 6))
        .chain([S_ENDPGM])
        .collect()
}

pub fn binary() -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [GROUP, 1, 1];
    registers.wave_size = 64;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words().iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// What thread `thread` stores: its wave's count of lanes in the mask if it is lane 63, else 0.
pub fn expected(thread: u32) -> u32 {
    if thread & 63 != 63 {
        return 0;
    }
    let first = thread / 64 * 64;
    let bound = 6 - thread / 64;
    (first..first + 64)
        .filter(|t| (t & 7) > 2 && (t & 7) < bound)
        .count() as u32
}
