//! `s_bcnt1_i32_b64` of a mask made inside a loop whose lanes leave at different turns (GTA VI's
//! compaction code, program 44c73da7). Thread `t` of wave `w` goes round `min(t & 7, 7 - w)`
//! times (`v_cmp_gt_u32 vcc, trip, turn; s_and_saveexec_b64; s_cbranch_execz` out). Each turn the
//! mask is `v_cmp_eq_u32 s[10:11], 1, t & 1` under the narrowed EXEC (the odd lanes still in the
//! loop), and lane 63 (`v_cmpx_eq_u32 63`, `s_cbranch_execz`), if it is still in the loop, adds
//! the mask's count to its v8. The loop turns a different number of times in each wave, so the
//! translator makes it turn until no thread of the group wants another turn. Lane 63 stores
//! v8, the others 0. `llvm-mc -mcpu=gfx1013 -mattr=-wavefrontsize32,+wavefrontsize64` assembled
//! the words. Used by `shader gfx10_loop_bcnt` and, on the device, `gpu gfx10_loop_bcnt`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{S_ENDPGM, store};

/// Four user words, group x.
pub const RESOURCES: u32 = 0x88;
pub const GROUP: u32 = 128;

const BODY: [u32; 24] = [
    0x3604_0087, // v_and_b32 v2, 7, v0
    0x2c08_0086, // v_lshrrev_b32 v4, 6, v0
    0x4c0e_0887, // v_sub_nc_u32 v7, 7, v4
    0x2604_0f02, // v_min_u32 v2, v2, v7
    0x7e06_0280, // v_mov_b32 v3, 0
    0x7e10_0280, // v_mov_b32 v8, 0
    0x360a_00bf, // v_and_b32 v5, 63, v0
    0x3612_0081, // v_and_b32 v9, 1, v0
    0xbe8e_047e, // s_mov_b64 s[14:15], exec
    0x7d88_0702, // LOOP: v_cmp_gt_u32 vcc, v2, v3
    0xbe90_246a, // s_and_saveexec_b64 s[16:17], vcc
    0xbf88_000a, // s_cbranch_execz DONE
    0x7d84_1281, // v_cmp_eq_u32 vcc, 1, v9
    0xbe8a_046a, // s_mov_b64 s[10:11], vcc
    0xbe92_047e, // s_mov_b64 s[18:19], exec
    0x7da4_0abf, // v_cmpx_eq_u32 63, v5
    0xbf88_0002, // s_cbranch_execz SKIP
    0xbe94_100a, // s_bcnt1_i32_b64 s20, s[10:11]
    0x4a10_1014, // v_add_nc_u32 v8, s20, v8
    0xbefe_0412, // SKIP: s_mov_b64 exec, s[18:19]
    0x4a06_0681, // v_add_nc_u32 v3, 1, v3
    0xbf82_fff3, // s_branch LOOP
    0xbefe_040e, // DONE: s_mov_b64 exec, s[14:15]
    0x3422_0082, // v_lshlrev_b32 v17, 2, v0: the thread's place
];

pub fn words() -> Vec<u32> {
    let words = BODY.iter();
    words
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
    (thread & 7).min(7 - thread / 64)
}

/// What thread `thread` stores: if it is lane 63, the sum over the turns it is in of the count
/// of odd lanes of its wave still in the loop, else 0.
pub fn expected(thread: u32) -> u32 {
    if thread & 63 != 63 {
        return 0;
    }
    let first = thread / 64 * 64;
    (0..trips(thread))
        .map(|turn| {
            (first..first + 64)
                .filter(|other| other & 1 == 1 && trips(*other) > turn)
                .count() as u32
        })
        .sum()
}
