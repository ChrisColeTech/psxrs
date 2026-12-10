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

/// The VOP2 lane reads and writes, whose lane select is a scalar source (Sea Islands ISA
/// §6.4; encodings from llvm-mc `-mcpu=bonaire`): s6 takes lane 37's v0, then only lane 3's v1
/// is set to it, and every lane stores v1 at byte `4 * l`.
pub const LANE_SELECT: [u32; 7] = [
    0x3404_0082, // v_lshlrev_b32 v2, 2, v0
    0x020d_4b00, // v_readlane_b32 s6, v0, 37
    0x7e02_0280, // v_mov_b32 v1, 0
    0x0403_0606, // v_writelane_b32 v1, s6, 3
    0xe070_1000, // buffer_store_dword v1, v2, s[0:3], 0 offen
    0x8000_0102,
    0xbf81_0000, // s_endpgm
];

/// What GCN leaves after `LANE_SELECT`: 37 at lane 3, 0 elsewhere.
pub fn lane_select_expected() -> Vec<u32> {
    (0..64).map(|lane| if lane == 3 { 37 } else { 0 }).collect()
}

/// A packed typed load: lane `l` loads the dword at byte `4 * l` through the V# in s[4:7] and
/// stores its four components at byte `16 * l` through the one in s[0:3]
/// (docs/waves/M7.md §14).
pub const PACKED_LOAD: [u32; 7] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0xe00c_1000, // buffer_load_format_xyzw v[4:7], v1, s[4:7], 0 offen
    0x8001_0401,
    0x3406_0084, // v_lshlrev_b32 v3, 4, v0
    0xe078_1000, // buffer_store_dwordx4 v[4:7], v3, s[0:3], 0 offen
    0x8000_0403,
    0xbf81_0000, // s_endpgm
];
/// `COMPUTE_PGM_RSRC2`: eight user SGPRs.
pub const PACKED_RESOURCES: u32 = 8 << 1;

/// The packed data formats' tests: data format, number format, lane `l`'s dword, and the
/// four floats the console reads from it. 10_11_11 float: x is 1 + l/64 (exponent 15), y the
/// denormal `l * 2^-20`, z 0.5 (a 10-bit float of exponent 14), w missing (1). 2_10_10_10
/// unorm: x is 16l, y 1023 - l, z l (of 1023), w `l & 3` (of 3).
pub fn packed_case(data: u32, lane: u32) -> (u32, [f32; 4]) {
    let l = lane & 63;
    match data {
        6 => {
            let word = (15 << 6 | l) | l << 11 | (14 << 5) << 22;
            let x = 1.0 + l as f32 / 64.0;
            (word, [x, l as f32 * 2f32.powi(-20), 0.5, 1.0])
        }
        _ => {
            let word = (l * 16) | ((1023 - l) << 10) | (l << 20) | ((l & 3) << 30);
            let unit = |value: u32, ones: u32| value as f32 / ones as f32;
            let values = [unit(l * 16, 1023), unit(1023 - l, 1023), unit(l, 1023)];
            (word, [values[0], values[1], values[2], unit(l & 3, 3)])
        }
    }
}

/// A buffer V# at `base` of `bytes` read as `data` and `number` formats, `dst_sel` xyzw.
pub fn typed_buffer(base: u64, bytes: u32, (data, number): (u32, u32)) -> Vec<u32> {
    let word3 = 0xfac | number << 12 | data << 15;
    vec![base as u32, (base >> 32) as u32 & 0xff, bytes, word3]
}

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
