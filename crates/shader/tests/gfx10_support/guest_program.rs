//! A compute program that reads guest memory through a pointer in VGPRs, as GTA VI's
//! GPU-driven programs do (`global_load_dword* v, v[n:n+1], off`): each lane's pointer is the
//! user words' base plus 16 times its number, read at -8 (two dwords), +2044 (one) and 0
//! (four). Each thread then stores the seven dwords, 48 bytes apart from the next thread's
//! (`PLACE`). `llvm-mc -mcpu=gfx1013` assembled the
//! words. Used by `shader gfx10_guest_loads` and, on the device, `gpu gfx10_guest_loads`.

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::shared_program::{PLACE, S_ENDPGM, store};

/// Six user words (the stores' V#, then the base), group x.
pub const RESOURCES: u32 = 0x8c;
pub const GROUP: u32 = 64;
/// The registers each thread stores, in order.
pub const STORED: [u8; 7] = [4, 5, 6, 7, 8, 9, 10];

pub const BODY: [u32; 12] = [
    0x3402_0084, // v_lshlrev_b32 v1, 4, v0
    0xd70f_6a02, // v_add_co_u32 v2, vcc, s4, v1
    0x0202_0204,
    0xd528_6a03, // v_add_co_ci_u32_e64 v3, vcc, s5, 0, vcc
    0x01a9_0005,
    0xdc34_8ff8, // global_load_dwordx2 v[4:5], v[2:3], off offset:-8
    0x047d_0002,
    0xdc30_87fc, // global_load_dword v6, v[2:3], off offset:2044
    0x067d_0002,
    0xdc38_8000, // global_load_dwordx4 v[7:10], v[2:3], off
    0x077d_0002,
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
];
/// Dwords between two threads' stores (`PLACE`: 48 bytes a thread).
pub const STRIDE: usize = 12;

/// Where lane `lane` reads its seven dwords, from the base.
pub fn reads(lane: u64) -> [i64; 7] {
    let at = 16 * lane as i64;
    [at - 8, at - 4, at + 2044, at, at + 4, at + 8, at + 12]
}

pub fn words() -> Vec<u32> {
    let stores = STORED
        .iter()
        .enumerate()
        .flat_map(|(index, register)| store(index, *register));
    let words = BODY.iter().chain(&PLACE).copied().chain(stores);
    words.chain([S_ENDPGM]).collect()
}

/// The program, with the stores' V# and the base in user data.
pub fn binary(user_words: [u32; 6]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user_words.to_vec());
    registers.workgroup_size = [GROUP, 1, 1];
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words().iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}
