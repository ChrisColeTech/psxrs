//! `s_cbranch_vccz` where the lanes may disagree, shaped like GTA VI's first dispatch
//! (`shaders.rpf@9e93be9`, 373d02fd, a wave of 64: `s_mov_b32 s0, 1.0` under
//! `v_cmp_le_f32 vcc` and `s_cbranch_vccz`, s0 read after the block at word 0x158): v1 = 0,
//! s5 = 0; a VCC compare; `s_cbranch_vccz` past `s_mov_b32 s5, 9` and
//! `v_mov_b32 v1, 7`; v2 = s5; each thread stores v1 and v2. The console branches only where
//! no lane's VCC bit is set, and otherwise runs the block in every lane on. `llvm-mc
//! -mcpu=gfx1013 -mattr=+wavefrontsize64` assembled the words. Used by `shader gfx10_vccz` and,
//! on the device, `gpu gfx10_vccz`.

use shader::gfx10::WaveSize;
use shader::{ShaderBinary, disassemble_gfx10};

use super::or_program;
use super::shared_program::{PLACE, S_ENDPGM, store};
use super::wave::{LANES, Wave};

/// `v_cmp_gt_u32 vcc, 5, v0` (lanes 0-4 set: they disagree), and with v3 = 3 in every lane
/// `v_cmp_gt_u32 vcc, 5, v3` (every lane set) and `v_cmp_gt_u32 vcc, 2, v3` (none).
pub const SPLIT: u32 = 0x7d88_0085;
pub const ALL: u32 = 0x7d88_0685;
pub const NONE: u32 = 0x7d88_0682;

pub fn words(compare: u32) -> Vec<u32> {
    let body = [
        0x7e06_0283, // v_mov_b32 v3, 3
        0x7e02_0280, // v_mov_b32 v1, 0
        0xbe85_0380, // s_mov_b32 s5, 0
        compare,
        0xbf86_0002, // s_cbranch_vccz past the next two
        0xbe85_0389, // s_mov_b32 s5, 9 (the game's s0 = 1.0; s[0:3] is the store's V#)
        0x7e02_0287, // v_mov_b32 v1, 7
        0x7e04_0205, // v_mov_b32 v2, s5
    ];
    let stores = store(0, 1).into_iter().chain(store(1, 2));
    let words = body.iter().chain(&PLACE).copied().chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// The program in one group of 64 threads, in waves of 64.
pub fn binary(compare: u32) -> ShaderBinary {
    let mut binary = or_program::binary(64);
    binary.registers.wave_size = 64;
    binary.code = words(compare)
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    binary
}

/// What the console stores: the 64-lane interpreter's two dwords for each thread.
pub fn expected(compare: u32) -> Vec<[u32; 2]> {
    let code: Vec<u8> = words(compare)
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let decoded = disassemble_gfx10(WaveSize::Wave64, &code).expect("decodes");
    let mut wave = Wave::new(&[0; 4]);
    wave.run(&decoded);
    (0..LANES as u32)
        .map(|lane| [0, 4].map(|at| wave.stored[&(48 * lane + at)]))
        .collect()
}
