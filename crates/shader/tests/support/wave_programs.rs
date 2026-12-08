//! The two shapes of side finding #11, as gfx7 compute programs for the wave model
//! (docs/waves/M7.md §12), bytes as `llvm-mc -arch=amdgcn -mcpu=bonaire` encodes them. The V#
//! is in user SGPRs 0-3. Shared by `shader`'s `wave_model.rs` and `gpu`'s device test.

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// Divergent same-address stores: the odd lanes store their lane at byte 0, lanes 0-39 (both
/// halves) at byte 4, lanes 0-19 each at 8 + 4 * lane.
pub const SAME_ADDRESS: [u32; 20] = [
    0x3602_0081, // v_and_b32 v1, 1, v0
    0x7d84_0281, // v_cmp_eq_u32 vcc, 1, v1
    0xbe84_246a, // s_and_saveexec_b64 s[4:5], vcc
    0x7e04_0280, // v_mov_b32 v2, 0
    0xe070_1000, // buffer_store_dword v0, v2, s[0:3], 0 offen
    0x8000_0002,
    0x88fe_047e, // s_or_b64 exec, exec, s[4:5]
    0x7d88_00a8, // v_cmp_gt_u32 vcc, 40, v0
    0xbe84_246a, // s_and_saveexec_b64 s[4:5], vcc
    0x7e04_0284, // v_mov_b32 v2, 4
    0xe070_1000, // buffer_store_dword v0, v2, s[0:3], 0 offen
    0x8000_0002,
    0x88fe_047e, // s_or_b64 exec, exec, s[4:5]
    0x7d88_0094, // v_cmp_gt_u32 vcc, 20, v0
    0xbe84_246a, // s_and_saveexec_b64 s[4:5], vcc
    0x3404_0082, // v_lshlrev_b32 v2, 2, v0
    0x4a04_0488, // v_add_i32 v2, vcc, 8, v2
    0xe070_1000, // buffer_store_dword v0, v2, s[0:3], 0 offen
    0x8000_0002,
    0xbf81_0000, // s_endpgm
];

/// An uneven loop with a cross-lane LDS read: lane `l` runs `(l & 3) + 1` times, each time
/// adding the LDS word of lane `l ^ 32` (the other half) to its sum and writing the sum to its
/// own word; then it stores the sum at byte `4 * l`.
pub const UNEVEN_LOOP: [u32; 26] = [
    0x3406_0082, // v_lshlrev_b32 v3, 2, v0
    0x7e08_0280, // v_mov_b32 v4, 0
    0x360a_0083, // v_and_b32 v5, 3, v0
    0x4a0a_0a81, // v_add_i32 v5, vcc, 1, v5
    0xbefc_03c1, // s_mov_b32 m0, -1
    0xd834_0000, // ds_write_b32 v3, v0
    0x0000_0003,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0xbe84_047e, // s_mov_b64 s[4:5], exec
    0x3a0c_06ff, // v_xor_b32 v6, 0x80, v3
    0x0000_0080,
    0xd8d8_0000, // loop: ds_read_b32 v7, v6
    0x0700_0006,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0x4a08_0f04, // v_add_i32 v4, vcc, v4, v7
    0xd834_0000, // ds_write_b32 v3, v4
    0x0000_0403,
    0xbf8c_007f, // s_waitcnt lgkmcnt(0)
    0x4e0a_0a81, // v_subrev_i32 v5, vcc, 1, v5
    0x7d8a_0a80, // v_cmp_ne_u32 vcc, 0, v5
    0x87fe_6a7e, // s_and_b64 exec, exec, vcc
    0xbf89_fff5, // s_cbranch_execnz loop
    0xbefe_0404, // s_mov_b64 exec, s[4:5]
    0xe070_1000, // buffer_store_dword v4, v3, s[0:3], 0 offen
    0x8000_0403,
    0xbf81_0000, // s_endpgm
];

/// `COMPUTE_PGM_RSRC2`: four user SGPRs, and for the loop one 512-byte block of LDS.
pub const STORE_RESOURCES: u32 = 4 << 1;
pub const LOOP_RESOURCES: u32 = 4 << 1 | 1 << 15;

/// A raw buffer V# at `base` of `bytes`: 32-bit uint, `dst_sel` xyzw.
pub fn buffer(base: u64, bytes: u32) -> Vec<u32> {
    vec![base as u32, (base >> 32) as u32 & 0xff, bytes, 0x0002_4fac]
}

/// One group of 64 threads, the V# in its user data.
pub fn program(words: &[u32], user: Vec<u32>) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = [64, 1, 1];
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// What the console leaves after `SAME_ADDRESS`: the last active lane at each address.
pub fn same_address_expected() -> Vec<u32> {
    let mut words = vec![63, 39];
    words.extend(0..20);
    words
}

/// What the console leaves after `UNEVEN_LOOP`, its lanes in lockstep: each pass, every lane
/// still looping reads the other half's word, then writes its sum.
pub fn uneven_loop_expected() -> Vec<u32> {
    let mut lds: Vec<u32> = (0..64).collect();
    let mut sums = [0u32; 64];
    let mut left: Vec<u32> = (0..64).map(|lane| (lane & 3) + 1).collect();
    while left.iter().any(|count| *count > 0) {
        let looping: Vec<usize> = (0..64).filter(|lane| left[*lane] > 0).collect();
        let read: Vec<u32> = looping.iter().map(|lane| lds[lane ^ 32]).collect();
        for (lane, value) in looping.iter().zip(read) {
            sums[*lane] = sums[*lane].wrapping_add(value);
            lds[*lane] = sums[*lane];
            left[*lane] -= 1;
        }
    }
    sums.to_vec()
}
