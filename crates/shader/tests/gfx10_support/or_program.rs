//! A wave of 32's OR over its lanes, as GTA VI's compute programs make it
//! (`translate/gfx10/lanes/reduce.rs`), inside a loop that lanes leave by EXEC: each thread
//! has bit `lane` (v1) and leaves after `thread & 7` turns (v2); each turn ORs the bits of
//! the lanes still on, a row of 16 at a time, and the lanes on shift them into v3 (lanes
//! 0-15) and v5 (lanes 16-31), and add the first lane on's thread number to v7
//! (`v_readfirstlane_b32`); the loop counts its turns in s6, which goes on after a lane has
//! left, and is put in v6 after it. Each thread stores v3, v5, v7 and v6. `llvm-mc
//! -mcpu=gfx1013 -mattr=+wavefrontsize32` assembled the words. Used by `shader gfx10_wave_or`
//! and `gfx10_wave_words`, and on the device by `gpu gfx10_wave_or`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{PLACE, S_ENDPGM, store};

/// Four user words, group x, no shared memory.
pub const RESOURCES: u32 = 0x88;
/// The registers each thread stores, in order. v6 is the wave's count of turns: before scalars
/// followed the wave (`translate/kept_words/wave_follow.rs`), the 24 lanes of 32 that left
/// early stored their own count on the device, not 6.
pub const STORED: [u8; 4] = [3, 5, 7, 6];
/// The turns the loop may take, and the lanes of a wave.
const TURNS: u32 = 6;
const LANES: u32 = 32;
const ROW: u32 = 16;

pub const BODY: [u32; 37] = [
    0xd51a_0001, // v_lshlrev_b32 v1, v0, 1
    0x0201_0300,
    0x3604_0087, // v_and_b32 v2, 7, v0
    0x7e06_0280, // v_mov_b32 v3, 0
    0x7e0a_0280, // v_mov_b32 v5, 0
    0x7e0e_0280, // v_mov_b32 v7, 0
    0xbe94_037e, // s_mov_b32 s20, exec_lo
    0xbe86_0380, // s_mov_b32 s6, 0
    0x7da2_0406, // LOOP: v_cmpx_lt_u32 s6, v2
    0xbf88_0019, // s_cbranch_execz OUT
    0xbeea_407e, // s_orn2_saveexec_b32 vcc_lo, exec_lo
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x0208_0280, // v_cndmask_b32 v4, 0, v1, vcc_lo
    0x3808_08fa, // v_or_b32_dpp v4, v4, v4 row_shr:1
    0xff01_1104,
    0x3808_08fa, // v_or_b32_dpp v4, v4, v4 row_shr:2
    0xff01_1204,
    0x3808_08fa, // v_or_b32_dpp v4, v4, v4 row_shr:4
    0xff01_1404,
    0x3808_08fa, // v_or_b32_dpp v4, v4, v4 row_shr:8
    0xff01_1804,
    0xbefe_036a, // s_mov_b32 exec_lo, vcc_lo
    0xd760_0008, // v_readlane_b32 s8, v4, 15
    0x0201_1f04,
    0xd760_0009, // v_readlane_b32 s9, v4, 31
    0x0201_3f04,
    0x3406_0681, // v_lshlrev_b32 v3, 1, v3
    0x3a06_0608, // v_xor_b32 v3, s8, v3
    0x340a_0a81, // v_lshlrev_b32 v5, 1, v5
    0x3a0a_0a09, // v_xor_b32 v5, s9, v5
    0x7e14_0500, // v_readfirstlane_b32 s10, v0
    0x4a0e_0e0a, // v_add_nc_u32 v7, s10, v7
    0x8006_8106, // s_add_u32 s6, s6, 1
    0xbf0a_8606, // s_cmp_lt_u32 s6, 6
    0xbf85_ffe5, // s_cbranch_scc1 LOOP
    0xbefe_0314, // OUT: s_mov_b32 exec_lo, s20
    0x7e0c_0206, // v_mov_b32 v6, s6
];

/// A block that threads 0 to 4 of the group run writes s5 = 7 over 3; after it every thread
/// stores s5 (v1). The wave with one of those threads stores 7 in every lane, the others 3.
pub const BRANCH: [u32; 8] = [
    0x7e02_0280, // v_mov_b32 v1, 0
    0xbe85_0383, // s_mov_b32 s5, 3
    0xbe94_037e, // s_mov_b32 s20, exec_lo
    0x7da8_0085, // v_cmpx_gt_u32 5, v0
    0xbf88_0001, // s_cbranch_execz past the next
    0xbe85_0387, // s_mov_b32 s5, 7
    0xbefe_0314, // s_mov_b32 exec_lo, s20
    0x7e02_0205, // v_mov_b32 v1, s5
];
/// The threads `BRANCH` runs, as `v_cmpx_gt_u32 5, v0` has them.
const BRANCH_THREADS: u32 = 5;

pub fn words() -> Vec<u32> {
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    let words = BODY.iter().chain(&PLACE).copied().chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// `BRANCH` in a group of `threads`, in waves of 32, and what the console stores.
pub fn branch(threads: u32) -> (ShaderBinary, Vec<Option<u32>>) {
    let mut binary = binary(threads);
    let words = BRANCH.iter().chain(&PLACE).copied().chain(store(0, 1));
    let words: Vec<u32> = words.chain([S_ENDPGM]).collect();
    binary.code = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let mut stored = vec![None; 12 * threads as usize];
    for thread in 0..threads {
        let wave = thread / LANES * LANES;
        let ran = (wave..wave + LANES).any(|other| other < threads && other < BRANCH_THREADS);
        stored[12 * thread as usize] = Some(if ran { 7 } else { 3 });
    }
    (binary, stored)
}

/// The program in a group of `threads` along x, in waves of 32.
pub fn binary(threads: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [threads, 1, 1];
    registers.wave_size = LANES;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words().iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// What the console stores for `threads` threads, by dword: each thread's four registers
/// at its 12 dwords (`PLACE`), by the ISA's rules for the wave.
pub fn expected(threads: u32) -> Vec<Option<u32>> {
    let mut stored = vec![None; 12 * threads as usize];
    for wave in 0..threads.div_ceil(LANES) {
        let lanes: Vec<u32> = (0..LANES)
            .filter(|lane| wave * LANES + lane < threads)
            .collect();
        let turns_of = |lane: u32| (wave * LANES + lane) & 7;
        let (mut low, mut high, mut firsts) = (vec![0u32; 32], vec![0u32; 32], vec![0u32; 32]);
        let mut turn = 0;
        while turn < TURNS {
            let on: Vec<u32> = lanes
                .iter()
                .copied()
                .filter(|l| turns_of(*l) > turn)
                .collect();
            if on.is_empty() {
                break;
            }
            let bits = |lower: bool| {
                let half = on.iter().filter(|l| (**l < ROW) == lower);
                half.fold(0, |all, l| all | 1 << l)
            };
            let (rows_low, rows_high) = (bits(true), bits(false));
            // `v_readfirstlane_b32` of the thread's number: the first lane still on.
            let first = wave * LANES + on[0];
            for lane in on.iter().map(|it| *it as usize) {
                low[lane] = low[lane] << 1 ^ rows_low;
                high[lane] = high[lane] << 1 ^ rows_high;
                firsts[lane] = firsts[lane].wrapping_add(first);
            }
            turn += 1;
        }
        for lane in lanes.iter().map(|it| *it as usize) {
            let thread = wave as usize * LANES as usize + lane;
            let values = [low[lane], high[lane], firsts[lane], turn];
            for (index, value) in values.into_iter().enumerate() {
                stored[12 * thread + index] = Some(value);
            }
        }
    }
    stored
}
