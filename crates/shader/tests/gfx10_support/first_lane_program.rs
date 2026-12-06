//! `v_readfirstlane_b32` of a value that differs between lanes, in a compute program: each
//! lane's v1 is 3 times its number, lanes 0 to 7 are turned off (`v_cmpx_lt_u32 7, v0`), and
//! each thread stores what the first lane on held. `llvm-mc -mcpu=gfx1013` assembled the
//! words. Used by `shader gfx10_first_lane` and, on the device, `gpu gfx10_first_lane`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{S_ENDPGM, store};

/// Four user words (the stores' V#), group x.
pub const RESOURCES: u32 = 0x88;
pub const GROUP: u32 = 64;
/// Lanes below this are off at the read.
pub const OFF_BELOW: u32 = 8;

/// The program; `wave64` restores EXEC as a wave of 64 does.
pub fn words(wave64: bool) -> Vec<u32> {
    let restore = match wave64 {
        true => 0xbefe_04c1,  // s_mov_b64 exec, -1
        false => 0xbefe_03c1, // s_mov_b32 exec_lo, -1
    };
    let body = [
        0x1602_0083, // v_mul_u32_u24 v1, 3, v0
        0x7da2_0087, // v_cmpx_lt_u32 7, v0
        0x7e08_0501, // v_readfirstlane_b32 s4, v1
        0x7e04_0204, // v_mov_b32 v2, s4
        restore,
        0x3422_0082, // v_lshlrev_b32 v17, 2, v0
    ];
    body.into_iter()
        .chain(store(0, 2))
        .chain([S_ENDPGM])
        .collect()
}

/// What thread `thread` stores: the first lane on in its wave of `wave` lanes, times 3.
pub fn expected(thread: u32, wave: u32) -> u32 {
    let first = (thread / wave) * wave;
    3 * first.max(OFF_BELOW)
}

pub fn binary(wave: u32) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 4]);
    registers.workgroup_size = [GROUP, 1, 1];
    registers.wave_size = wave;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    let code = words(wave == 64)
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code,
        registers,
    }
}
