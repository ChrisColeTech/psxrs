//! `v_mbcnt_lo/hi_u32_b32` over a mask, inside an `s_cbranch_execz` block whose EXEC is that
//! mask written another way (GTA VI's compaction code, program 44c73da7): thread `t` is in the
//! mask when `t & 7` is 3 or 4. The mask is `A AND (B AND C)` and EXEC `((A AND B) AND C)`, with
//! A = `t & 7 > 2`, B = `t & 7 < 6`, C = `t & 3 != 1`. A thread in the block stores the count of
//! the mask's lanes below its own in v5 and v6; the others store 0. `llvm-mc -mcpu=gfx1013
//! -mattr=-wavefrontsize32,+wavefrontsize64` assembled the words. Used by `shader gfx10_mbcnt`
//! (the IR for every thread of two waves) and on the device by `gpu gfx10_mbcnt`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{S_ENDPGM, store};

/// Four user words, group x.
pub const RESOURCES: u32 = 0x88;
pub const GROUP: u32 = 128;
/// The dwords each thread stores: two, so the group fits the device test's 4 KiB buffer.
pub const STRIDE: u32 = 2;
/// `v_lshlrev_b32 v17, 3, v0`: the thread's place, 8 bytes on.
const PLACE: u32 = 0x3422_0083;

const BODY: [u32; 21] = [
    0x3604_0087, // v_and_b32 v2, 7, v0
    0x7e0a_0280, // v_mov_b32 v5, 0
    0x7e0c_0280, // v_mov_b32 v6, 0
    0x3606_0083, // v_and_b32 v3, 3, v0
    0x7d82_0482, // v_cmp_lt_u32 vcc, 2, v2
    0xbe90_046a, // s_mov_b64 s[16:17], vcc
    0x7d88_0486, // v_cmp_gt_u32 vcc, 6, v2
    0xbe8c_046a, // s_mov_b64 s[12:13], vcc
    0x7d8a_0681, // v_cmp_ne_u32 vcc, 1, v3
    0xbe92_046a, // s_mov_b64 s[18:19], vcc
    0x8788_120c, // s_and_b64 s[8:9], s[12:13], s[18:19]
    0x878a_0810, // s_and_b64 s[10:11], s[16:17], s[8:9]
    0x8794_0c10, // s_and_b64 s[20:21], s[16:17], s[12:13]
    0x8794_1214, // s_and_b64 s[20:21], s[20:21], s[18:19]
    0xbe8e_2414, // s_and_saveexec_b64 s[14:15], s[20:21]
    0xbf88_0005, // s_cbranch_execz 5
    0xd765_0005, // v_mbcnt_lo_u32_b32 v5, s10, 0
    0x0201_000a,
    0xd766_0005, // v_mbcnt_hi_u32_b32 v5, s11, v5
    0x0202_0a0b,
    0x7e0c_0305, // v_mov_b32 v6, v5
];
/// `s_mov_b64 exec, s[14:15]`: every lane again.
const RESTORE: u32 = 0xbefe_040e;

pub fn words() -> Vec<u32> {
    let stores = [5, 6]
        .into_iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, register));
    let words = BODY.iter().chain(&[RESTORE, PLACE]);
    words.copied().chain(stores).chain([S_ENDPGM]).collect()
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

/// Whether thread `thread` is in the mask.
fn in_mask(thread: u32) -> bool {
    matches!(thread & 7, 3 | 4)
}

/// What thread `thread` stores in v5 and v6 (both the same): the mask's lanes of its wave
/// below its own, if it is in the mask (EXEC) and so runs the block, else 0.
pub fn expected(thread: u32) -> u32 {
    if !in_mask(thread) {
        return 0;
    }
    let first = thread / 64 * 64;
    (first..thread).filter(|other| in_mask(*other)).count() as u32
}
