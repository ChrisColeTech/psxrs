//! GTA VI's wave-64 programs that let lane 0 alone compute a value and read it with
//! `v_readfirstlane_b32` once EXEC is every lane again: `s_sub_u32 vcc_lo, 0, exec_lo; s_subb_u32
//! vcc_hi, 0, exec_hi; s_mov_b64 exec, vcc` (`-exec`, with every lane on, is lane 0 alone), the
//! value, `s_mov_b64 exec, -1`, the read. The group is 16 x 16 (four waves). The words come from
//! the ISA's encodings (`llvm-mc` isn't installed here). Used by `shader gfx10_lane_zero`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{S_ENDPGM, store};

/// Four user words, group x, thread numbers x and y.
pub const RESOURCES: u32 = 0x88 | 1 << 11;
pub const WIDTH: u32 = 16;
pub const HEIGHT: u32 = 16;

/// Lane 0 stores `3 x + y` of its own place; every thread stores what lane 0 held.
pub fn words() -> Vec<u32> {
    let body = [
        0x806a_7e80, // s_sub_u32 vcc_lo, 0, exec_lo
        0x826b_7f80, // s_subb_u32 vcc_hi, 0, exec_hi
        0xbefe_046a, // s_mov_b64 exec, vcc
        0x160a_0083, // v_mul_u32_u24 v5, 3, v0
        0x4a0c_0b01, // v_add_nc_u32 v6, v1, v5
        0xbefe_04c1, // s_mov_b64 exec, -1
        0x7e10_0506, // v_readfirstlane_b32 s8, v6
        0x7e04_0208, // v_mov_b32 v2, s8
        0xd746_0011, // v_lshl_add_u32 v17, v1, 4, v0
        0x0401_0901,
        0x3422_2282, // v_lshlrev_b32 v17, 2, v17
    ];
    body.into_iter()
        .chain(store(0, 2))
        .chain([S_ENDPGM])
        .collect()
}

pub fn binary() -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [WIDTH, HEIGHT, 1];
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

/// What thread (`x`, `y`) stores: its wave's lane 0 is the linear thread `64 w`, at x = 0 and
/// y = 4 w, so `3 * 0 + 4 w` (x first: `x + 16 y`).
pub fn expected(x: u32, y: u32) -> u32 {
    let linear = x + WIDTH * y;
    let first = linear / 64 * 64;
    3 * (first % WIDTH) + first / WIDTH
}
