//! `loop_bcnt_program.rs`'s uneven loop with TWO ways out, the shape of GTA VI's 44c73da7 second
//! loop: the top of the turn leaves by `s_cbranch_execz` (a lane whose trip count is done), and
//! the end of the turn narrows EXEC to the lanes under their cap (`v_cmpx_gt_u32`) and goes back
//! by `s_cbranch_execnz`, falling through when none is left. Thread `t` of wave `w` goes round
//! `min(t & 7, 8 - 5 w)` times: in wave 0 every lane leaves by the top (a lane at its trip
//! count), in wave 1 the lanes with a trip count of 3 or more leave by the fall-through after 3
//! turns, the others by the top at their own turn; and wave 0 turns 7 times, so the threads of
//! wave 1 that are done sit out the turns after. Everything after the loop is for every thread:
//! `v8 | v10 << 8 | v14 << 16` stored at `4 t` (the store the early leavers must make). The body
//! is `loop_bcnt_program.rs`'s (readlane, `s_bcnt1`, a neighbour's dword, store, atomic).
//! `llvm-mc -mcpu=gfx1013 -mattr=-wavefrontsize32,+wavefrontsize64` assembled the words; the two
//! branches' offsets are by hand. Used by `shader gfx10_loop_exits` and, on the device,
//! `gpu gfx10_loop_exits`.

use std::collections::BTreeMap;

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{S_ENDPGM, store};

use super::loop_bcnt_program::{GROUP, RESOURCES};

const BODY: [u32; 59] = [
    0x3604_0087, // v_and_b32 v2, 7, v0
    0x2c08_0086, // v_lshrrev_b32 v4, 6, v0
    0x160e_0885, // v_mul_u32_u24 v7, 5, v4
    0x4c0e_0e88, // v_sub_nc_u32 v7, 8, v7 (the cap: 8 in wave 0, 3 in wave 1)
    0x7e06_0280, // v_mov_b32 v3, 0
    0x7e10_0280, // v_mov_b32 v8, 0
    0x7e14_0280, // v_mov_b32 v10, 0
    0x7e1c_0280, // v_mov_b32 v14, 0
    0x360a_00bf, // v_and_b32 v5, 63, v0
    0x3612_0081, // v_and_b32 v9, 1, v0
    0x3422_0082, // v_lshlrev_b32 v17, 2, v0
    0x4a1a_0081, // v_add_nc_u32 v13, 1, v0
    0x361a_1abf, // v_and_b32 v13, 63, v13
    0x3630_00c0, // v_and_b32 v24, 64, v0
    0x381a_310d, // v_or_b32 v13, v13, v24
    0x341a_1a82, // v_lshlrev_b32 v13, 2, v13
    0x7e2a_0281, // v_mov_b32 v21, 1
    0x7e2c_0280, // v_mov_b32 v22, 0
    0x7e2e_0280, // v_mov_b32 v23, 0
    0xd834_0000, // ds_write_b32 v17, v23
    0x0000_1711,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xbe8e_047e, // s_mov_b64 s[14:15], exec
    0x7d88_0702, // LOOP: v_cmp_gt_u32 vcc, v2, v3
    0xbe90_246a, // s_and_saveexec_b64 s[16:17], vcc
    0xbf88_001c, // s_cbranch_execz DONE (exit 1)
    0xd834_0000, // ds_write_b32 v17, v3
    0x0000_0311,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xd8d8_0000, // ds_read_b32 v12, v13
    0x0c00_000d,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0x4a1c_1d0c, // v_add_nc_u32 v14, v12, v14
    0xd760_0016, // v_readlane_b32 s22, v2, 5
    0x0201_0b02,
    0x4a14_1416, // v_add_nc_u32 v10, s22, v10
    0x7d84_1281, // v_cmp_eq_u32 vcc, 1, v9
    0xbe8a_046a, // s_mov_b64 s[10:11], vcc
    0xbe92_047e, // s_mov_b64 s[18:19], exec
    0x7da4_0abf, // v_cmpx_eq_u32 63, v5
    0xbf88_0002, // s_cbranch_execz SKIP
    0xbe94_100a, // s_bcnt1_i32_b64 s20, s[10:11]
    0x4a10_1014, // v_add_nc_u32 v8, s20, v8
    0xbefe_0412, // SKIP: s_mov_b64 exec, s[18:19]
    0x3424_0689, // v_lshlrev_b32 v18, 9, v3
    0x4a24_2312, // v_add_nc_u32 v18, v18, v17
    0x4a28_0700, // v_add_nc_u32 v20, v0, v3
    0xe070_1200, // buffer_store_dword v20, v18, s[0:3], 0 offen offset:512
    0x8000_1412,
    0xe0c8_1ffc, // buffer_atomic_add v21, v22, s[0:3], 0 offen offset:4092
    0x8000_1516,
    0x4a06_0681, // v_add_nc_u32 v3, 1, v3
    0x7da8_0707, // v_cmpx_gt_u32 v7, v3 (the lanes under their cap stay)
    0xbf89_ffe1, // s_cbranch_execnz LOOP (the fall-through is exit 2)
    0xbefe_040e, // DONE: s_mov_b64 exec, s[14:15]
    0x3414_1488, // v_lshlrev_b32 v10, 8, v10
    0x341c_1c90, // v_lshlrev_b32 v14, 16, v14
    0x3810_1508, // v_or_b32 v8, v8, v10
    0x3810_1d08, // v_or_b32 v8, v8, v14
];

pub fn words() -> Vec<u32> {
    BODY.iter()
        .copied()
        .chain(store(0, 8))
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

/// How many times thread `thread` goes round.
fn trips(thread: u32) -> u32 {
    (thread & 7).min(8 - 5 * (thread / 64))
}

/// The stores each thread makes by byte offset, and the sum the atomic adds, by the ISA's
/// definition: the model of a wave, turn by turn, lane by lane.
pub fn expected() -> (Vec<BTreeMap<u32, u32>>, u32) {
    let mut stores = vec![BTreeMap::new(); GROUP as usize];
    let mut added = 0;
    for first in [0, 64] {
        let lanes = first..first + 64;
        let (mut v8, mut v10, mut v14) = ([0u32; 64], [0u32; 64], [0u32; 64]);
        let mut shared = [0u32; 64];
        for turn in 0.. {
            let alive: Vec<bool> = lanes.clone().map(|t| trips(t) > turn).collect();
            if !alive.contains(&true) {
                break;
            }
            for lane in (0..64).filter(|lane| alive[*lane]) {
                shared[lane] = turn;
            }
            for lane in (0..64).filter(|lane| alive[*lane]) {
                v14[lane] += shared[(lane + 1) & 63];
                // Lane 5's `v2` is its trip count before the cap.
                v10[lane] += 5;
                let thread = first + lane as u32;
                stores[thread as usize].insert(4 * thread + 512 * (turn + 1), thread + turn);
                added += 1;
            }
            if alive[63] {
                let odd = (0..64).filter(|lane| alive[*lane] && lane & 1 == 1);
                v8[63] += odd.count() as u32;
            }
        }
        for lane in 0..64 {
            let thread = (first as usize) + lane;
            let word = v8[lane] | v10[lane] << 8 | v14[lane] << 16;
            stores[thread].insert(4 * thread as u32, word);
        }
    }
    (stores, added)
}
