//! A lane mask read as words, as GTA VI's compute programs elect a lane
//! (`translate/gfx10/lanes/ballot.rs`): thread `t` is in the mask when `t & 7` is above a limit;
//! `s_ff1_i32_b32/b64` finds the lowest lane of the mask, `s_lshl_b32/b64` makes its one-hot
//! mask, `s_and_saveexec` narrows EXEC to that lane (a 64-bit integer pair read as a mask), and
//! under the mask's own lanes `s_sub_u32` (and `s_subb_u32`) negate EXEC. Each thread stores
//! the index, the one-hot words, the negated EXEC words and whether it was the elected lane.
//! The words were assembled by hand from the ISA's encodings (`llvm-mc` isn't installed here).
//! Used by `shader gfx10_elect` and on the device by `gpu gfx10_elect`, in waves of 32 and 64.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{PLACE, S_ENDPGM, store};

/// Four user words, group x, no shared memory.
pub const RESOURCES: u32 = 0x88;
/// The registers each thread stores, in order.
pub const STORED: [u8; 6] = [3, 4, 5, 6, 7, 9];

const AND_LIMIT: u32 = 0x3604_0087; // v_and_b32 v2, 7, v0
const ZERO_V5: u32 = 0x7e0a_0280; // v_mov_b32 v5, 0
const ZERO_V7: u32 = 0x7e0e_0280; // v_mov_b32 v7, 0
const ZERO_V9: u32 = 0x7e12_0280; // v_mov_b32 v9, 0
const ONE_V9: u32 = 0x7e12_0281; // v_mov_b32 v9, 1
const MOVES: [u32; 5] = [
    0x7e06_020a, // v_mov_b32 v3, s10
    0x7e08_020c, // v_mov_b32 v4, s12
    0x7e0a_020d, // v_mov_b32 v5, s13
    0x7e0c_020e, // v_mov_b32 v6, s14
    0x7e0e_020f, // v_mov_b32 v7, s15
];

/// `v_cmp_lt_u32 vcc, limit, v2`: the lanes whose `t & 7` is above `limit` (0 to 7).
fn compare(limit: u32) -> u32 {
    0x7d82_0400 | (0x80 + limit)
}

/// The words for a wave of `wave` lanes and the lanes `limit` leaves in the mask.
pub fn words(wave: u32, limit: u32) -> Vec<u32> {
    let head = [AND_LIMIT, ZERO_V9, ZERO_V5, ZERO_V7, compare(limit)];
    let body: Vec<u32> = match wave {
        32 => vec![
            0xbe88_036a, // s_mov_b32 s8, vcc_lo
            0xbe8a_1308, // s_ff1_i32_b32 s10, s8
            0x8f0c_0a81, // s_lshl_b32 s12, 1, s10
            0xbe92_3c0c, // s_and_saveexec_b32 s18, s12
            ONE_V9,
            0xbefe_0312, // s_mov_b32 exec_lo, s18
            0xbe90_3c6a, // s_and_saveexec_b32 s16, vcc_lo
            0x808e_7e80, // s_sub_u32 s14, 0, exec_lo
            0xbefe_0310, // s_mov_b32 exec_lo, s16
        ],
        _ => vec![
            0xbe88_046a, // s_mov_b64 s[8:9], vcc
            0xbe8a_1408, // s_ff1_i32_b64 s10, s[8:9]
            0x8f8c_0a81, // s_lshl_b64 s[12:13], 1, s10
            0xbe92_240c, // s_and_saveexec_b64 s[18:19], s[12:13]
            ONE_V9,
            0xbefe_0412, // s_mov_b64 exec, s[18:19]
            0xbe90_246a, // s_and_saveexec_b64 s[16:17], vcc
            0x808e_7e80, // s_sub_u32 s14, 0, exec_lo
            0x828f_7f80, // s_subb_u32 s15, 0, exec_hi
            0xbefe_0410, // s_mov_b64 exec, s[16:17]
        ],
    };
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    // Wave 32 has no high words: v5 and v7 stay 0, and the negated exec is s14 in v6.
    let moves: Vec<u32> = match wave {
        32 => vec![MOVES[0], MOVES[1], MOVES[3]],
        _ => MOVES.to_vec(),
    };
    let words = head.iter().chain(&body).chain(&moves).chain(&PLACE);
    words.copied().chain(stores).chain([S_ENDPGM]).collect()
}

/// The program in a group of `threads` along x, in waves of `wave`.
pub fn binary(wave: u32, threads: u32, limit: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [threads, 1, 1];
    registers.wave_size = wave;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words(wave, limit)
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect(),
        registers,
    }
}

/// What the console stores, by dword (12 a thread, `PLACE`), by the ISA's rules for each wave.
pub fn expected(wave: u32, threads: u32, limit: u32) -> Vec<Option<u32>> {
    let mut stored = vec![None; 12 * threads as usize];
    for first in (0..threads).step_by(wave as usize) {
        let lanes = first..first + wave;
        let on = |thread: u32| (thread & 7) > limit;
        let mask = lanes
            .clone()
            .fold(0u64, |all, t| all | u64::from(on(t)) << (t - first));
        let index = if mask == 0 {
            u32::MAX
        } else {
            mask.trailing_zeros()
        };
        // `s_lshl_b32` shifts by the low 5 bits of its count, `s_lshl_b64` by the low 6.
        let one_hot = match wave {
            32 => 1u64 << (index & 31),
            _ => 1u64 << (index & 63),
        };
        // EXEC under the mask's lanes is the mask; its negation is 64-bit in a wave of 64.
        let negated = match wave {
            32 => u64::from((mask as u32).wrapping_neg()),
            _ => mask.wrapping_neg(),
        };
        for thread in lanes.filter(|thread| *thread < threads) {
            let elected = u32::from(1u64 << (thread - first) == one_hot);
            let words = [
                index,
                one_hot as u32,
                (one_hot >> 32) as u32,
                negated as u32,
                (negated >> 32) as u32,
                elected,
            ];
            for (at, word) in words.into_iter().enumerate() {
                stored[12 * thread as usize + at] = Some(word);
            }
        }
    }
    stored
}
