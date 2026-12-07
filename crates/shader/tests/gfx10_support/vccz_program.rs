//! `s_cbranch_vccz` where the lanes may disagree, shaped like GTA VI's first dispatch
//! (`shaders.rpf@9e93be9`, 373d02fd, a wave of 64: `s_mov_b32 s0, 1.0` under
//! `v_cmp_le_f32 vcc` and `s_cbranch_vccz`, s0 read after the block at word 0x158): v3 = 3,
//! v4 = v0 & 31, v1 = 0, s5 = 0; a VCC compare; `s_cbranch_vccz` past `s_mov_b32 s5, 9` and
//! `v_mov_b32 v1, 7`; v2 = s5; each thread stores v1 and v2. The console branches only where
//! no lane of the wave has its VCC bit set, and otherwise runs the block in every lane on.
//! `llvm-mc -mcpu=gfx1013` assembled the words. Used by `shader gfx10_vccz` and, on the
//! device, `gpu gfx10_vccz`.

use shader::gfx10::WaveSize;
use shader::{ShaderBinary, disassemble_gfx10};

use super::or_program;
use super::shared_program::{PLACE, S_ENDPGM, store};
use super::wave::{LANES, Wave};

/// The compares, by the threads (of a group of 64) whose bit they set.
pub const CASES: [(&str, u32); 5] = [
    // v_cmp_gt_u32 vcc, 5, v0: threads 0-4, the low half of a wave of 64.
    ("0-4", 0x7d88_0085),
    // v_cmp_eq_u32 vcc, 40, v0: thread 40, the high half.
    ("40", 0x7d84_00a8),
    // v_cmp_eq_u32 vcc, 3, v4: threads 3 and 35, both halves.
    ("3 and 35", 0x7d84_0883),
    // v_cmp_gt_u32 vcc, 5, v3 and vcc, 2, v3: every thread, and none (v3 = 3 everywhere).
    ("all", 0x7d88_0685),
    ("none", 0x7d88_0682),
];

pub fn words(compare: u32) -> Vec<u32> {
    let body = [
        0x7e06_0283, // v_mov_b32 v3, 3
        0x3608_009f, // v_and_b32 v4, 31, v0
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

/// The program in one group of 64 threads, in waves of `wave`.
pub fn binary(compare: u32, wave: u32) -> ShaderBinary {
    let mut binary = or_program::binary(64);
    binary.registers.wave_size = wave;
    let code = words(compare)
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    binary.code = code;
    binary
}

/// GTA VI's other shape (`shaders.rpf@1b476e` at word 0x3b8, 1,504 programs): lanes 0-39 on
/// (`v_cmpx_gt_u32 40, v0`, the others leave by `s_cbranch_execz`); `s_cmp_eq_u32 0, N`;
/// `s_cselect_b64 vcc, exec, 0`; `s_orn2_b64 vcc, vcc, exec` (the lanes that are off set);
/// with `narrow`, `s_and_b64 exec, exec, vcc`; `s_cbranch_vccz` past `v_mov_b32 v1, 7`; EXEC
/// back; v2 = v1. The lanes that are off keep VCC from being 0, so the console runs the block
/// whatever SCC is.
pub fn orn2_words(scc_set: bool, narrow: bool) -> Vec<u32> {
    let compare = if scc_set { 0xbf06_8080 } else { 0xbf06_8180 };
    let mut body = vec![
        0x7e02_0280, // v_mov_b32 v1, 0
        0xbe8a_047e, // s_mov_b64 s[10:11], exec
        0x7da8_00a8, // v_cmpx_gt_u32 40, v0
        0xbf88_0005, // s_cbranch_execz to the end
        compare,     // s_cmp_eq_u32 0, 0 (set) or 0, 1 (clear)
        0x85ea_807e, // s_cselect_b64 vcc, exec, 0
        0x8bea_7e6a, // s_orn2_b64 vcc, vcc, exec
        0xbf86_0001, // s_cbranch_vccz past the next
        0x7e02_0287, // v_mov_b32 v1, 7
        0xbefe_040a, // s_mov_b64 exec, s[10:11]
        0x7e04_0301, // v_mov_b32 v2, v1
    ];
    if narrow {
        // s_and_b64 exec, exec, vcc before the branch, as the game does (word 0x3bd).
        body.insert(7, 0x87fe_6a7e);
        body[3] = 0xbf88_0006;
    }
    let stores = store(0, 1).into_iter().chain(store(1, 2));
    let words = body.iter().chain(&PLACE).copied().chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// That program in a group of 64, in waves of 64, and what the console stores: the block runs
/// in lanes 0-39, or, with EXEC narrowed to a clear VCC, in none.
pub fn orn2(scc_set: bool, narrow: bool) -> (ShaderBinary, Vec<[u32; 2]>) {
    let mut binary = or_program::binary(64);
    binary.registers.wave_size = LANES as u32;
    let words = orn2_words(scc_set, narrow);
    binary.code = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    let runs = |lane: usize| lane < 40 && (scc_set || !narrow);
    let expected = (0..LANES).map(|lane| if runs(lane) { [7, 7] } else { [0, 0] });
    (binary, expected.collect())
}

/// What the console stores for a wave of 64, by thread: v1 and v2, the 64-lane interpreter's.
pub fn interpreted(compare: u32) -> Vec<[u32; 2]> {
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

/// What the console stores in waves of `wave` lanes, by the rule: a wave runs the block in
/// every lane once one of its threads has the bit. `shader gfx10_vccz` checks it against the
/// interpreter for waves of 64.
pub fn expected(compare: u32, wave: usize) -> Vec<[u32; 2]> {
    let set: Vec<bool> = (0..LANES as u32).map(|lane| sets(compare, lane)).collect();
    (0..LANES)
        .map(|lane| {
            let first = lane / wave * wave;
            let any = set[first..first + wave].iter().any(|it| *it);
            if any { [7, 9] } else { [0, 0] }
        })
        .collect()
}

/// Whether `compare` sets thread `thread`'s bit.
pub fn sets(compare: u32, thread: u32) -> bool {
    match compare {
        0x7d88_0085 => thread < 5,
        0x7d84_00a8 => thread == 40,
        0x7d84_0883 => thread & 31 == 3,
        0x7d88_0685 => true,
        _ => false,
    }
}
