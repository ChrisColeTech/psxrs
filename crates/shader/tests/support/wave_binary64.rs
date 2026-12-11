//! A gfx7 compute program that uses every binary64 instruction the wave model has, bytes as
//! `llvm-mc -arch=amdgcn -mcpu=bonaire` encodes them. Shared by `shader`'s
//! `wave_binary64.rs` (the module validates) and `gpu`'s device test `wave_f64.rs` (its
//! results against the host's `f64`).

/// `COMPUTE_PGM_RSRC2`: twelve user SGPRs (three V#s).
pub const BINARY64_RESOURCES: u32 = 12 << 1;

/// `v_lshlrev_b32 v1, 6, v0`; load a, b, c; wait; the five operations; six conversions; store.
pub const BINARY64: [u32; 40] = [
    0x3402_0087,
    0xe034_1000,
    0x8000_0201,
    0xe034_1000,
    0x8800_0401,
    0xe034_1000,
    0x9000_0601,
    0xbf8c_007f,
    0xd2c8_0008, // v_add_f64 v[8:9], v[2:3], v[4:5]
    0x0002_0902,
    0xd2ca_000a, // v_mul_f64 v[10:11], v[2:3], v[4:5]
    0x0002_0902,
    0xd298_000c, // v_fma_f64 v[12:13], v[2:3], v[4:5], v[6:7]
    0x041a_0902,
    0x7e1c_5f02, // v_rcp_f64 v[14:15], v[2:3]
    0x7e20_1f02, // v_cvt_f32_f64 v16, v[2:3]
    0x7e24_0900, // v_cvt_f64_i32 v[18:19], v0
    0x7e28_2d00, // v_cvt_f64_u32 v[20:21], v0
    0x7e2c_2100, // v_cvt_f64_f32 v[22:23], v0
    0xe074_1000,
    0x8001_0801,
    0xe074_1000,
    0x8801_0a01,
    0xe074_1000,
    0x9001_0c01,
    0xe074_1000,
    0x9801_0e01,
    0xe070_1000,
    0xa001_1001,
    0xe074_1000,
    0xa801_1201,
    0xe074_1000,
    0xb001_1401,
    0xe074_1000,
    0xb801_1601,
    0xe074_1000,
    0xc001_0601,
    0xe074_1000,
    0x8002_0401,
    0xbf81_0000,
];
