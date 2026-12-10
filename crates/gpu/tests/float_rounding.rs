//! GCN's per-operation float rounding on the device, on both compute paths (docs/waves/F1.md).
//! Each VALU result is rounded to f32 when it is written, so a product never fuses into the
//! next sum, a product of -1 and +0 is -0, and +0 + -0 is +0. On a device whose compiler
//! rounds each operation alone (MoltenVK with Metal's safe math) a product is
//! `fma(l, r, -0.0)` and nothing carries `NoContraction`; any other device keeps the
//! decoration. Each program (`llvm-mc -mcpu=bonaire`) runs as one wave of 64, every lane
//! storing one word at `4 * lane`. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/lane_programs.rs"]
mod lane_programs;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use wave_memory::{GUEST, Memory, enabled};

/// `v_lshlrev_b32 v3, 2, v0`; `buffer_store_dword v2, v3, s[0:3], 0 offen`; `s_endpgm`.
const STORE_V2: [u32; 4] = [0x3406_0082, 0xe070_1000, 0x8000_0203, 0xbf81_0000];

/// `v_mov_b32 v1, s4`; `v_mov_b32 v4, s5`; `v_mov_b32 v5, s6`; `v_mul_f32 v2, v1, v4`;
/// `v_add_f32 v2, v2, v5`: two instructions, two roundings.
const MUL_THEN_ADD: [u32; 5] = [
    0x7e02_0204,
    0x7e08_0205,
    0x7e0a_0206,
    0x1004_0901,
    0x0604_0b02,
];

/// `v_mov_b32 v1, s4`; `v_mov_b32 v4, s5`; `v_mad_f32 v2, v1, v1, v4`; `v_add_f32 v2, v2,
/// v2`: one instruction, and still two roundings (`v_mad_f32` is not `v_fma_f32`), then a
/// doubling. The wave model's MSL has the product and sum in one expression (SPIRV-Cross puts
/// a value used once in the same block into its user), which Metal's safe math still fuses;
/// the lane path's kept the product in its own statement.
const MAD: [u32; 5] = [
    0x7e02_0204,
    0x7e08_0205,
    0xd282_0002,
    0x0412_0301,
    0x0604_0502,
];

/// `v_mov_b32 v1, s4`; `v_add_f32 v2, 0, v1`: `+0 + s4`.
const ADD_ZERO: [u32; 2] = [0x7e02_0204, 0x0604_0280];

/// `v_cvt_f32_u32 v1, v0`; `v_mul_f32 v2, s4, v1`: lane `l` stores `s4 * l`.
const SCALED_LANE: [u32; 2] = [0x7e02_0d00, 0x1004_0204];

/// a = 1 + 2^-12, c = -(1 + 2^-11): a * a = 1 + 2^-11 + 2^-24 rounds (to even) to 1 + 2^-11,
/// so the sum is 0. Fused into one rounding (`fma`) it is 2^-24.
const A: f32 = 1.0 + 1.0 / 4096.0;
const C: f32 = -(1.0 + 1.0 / 2048.0);

/// Runs `body` then `STORE_V2` with `user` after the output V#, on the wave model and on the
/// lane path, and checks each lane's word against `expected`, naming every path that differs.
fn check(body: &[u32], user: &[u32], expected: &[u32]) {
    if !enabled() {
        return;
    }
    let words: Vec<u32> = body.iter().chain(&STORE_V2).copied().collect();
    let mut sgprs = wave_programs::buffer(GUEST, 0x1000);
    sgprs.extend(user);
    let resources = (sgprs.len() as u32) << 1;
    let wave = Memory::new();
    let binary = wave_programs::program(&words, sgprs.clone());
    gpu::execute_wave(&binary, resources, [1, 1, 1], &wave)
        .unwrap_or_else(|error| panic!("wave model: {error:?}"));
    let lane = Memory::new();
    let binary = lane_programs::binary(&words, sgprs, resources, [64, 1, 1]);
    gpu::execute_lane(&binary, [1, 1, 1], &lane)
        .unwrap_or_else(|error| panic!("lane path: {error:?}"));
    let found = [("wave model", wave.read(64)), ("lane path", lane.read(64))];
    let wrong: Vec<String> = (found.iter())
        .filter(|(_, words)| words != expected)
        .map(|(path, words)| format!("{path} lane 0 {:#x}", words[0]))
        .collect();
    assert!(wrong.is_empty(), "expected {:#x}: {wrong:?}", expected[0]);
}

#[test]
fn a_multiply_then_an_add_round_twice() {
    assert_eq!(
        A.mul_add(A, C),
        2f32.powi(-24),
        "the fused reference must differ"
    );
    check(&MUL_THEN_ADD, &[A, A, C].map(f32::to_bits), &[0; 64]);
}

#[test]
fn a_multiply_add_rounds_twice() {
    assert_eq!(
        A.mul_add(A, C),
        2f32.powi(-24),
        "the fused reference must differ"
    );
    check(&MAD, &[A, C].map(f32::to_bits), &[0; 64]);
}

/// Whether the test runs on KosmicKrisp (`VK_DRIVER_FILES` names its manifest).
fn kosmickrisp() -> bool {
    std::env::var("VK_DRIVER_FILES").is_ok_and(|files| files.contains("kosmickrisp"))
}

/// +0 + -0 is +0 (IEEE 754): a compiler that ignores the sign of zero (Metal's fast math)
/// folds `x + 0.0` to `x` and keeps -0. KosmicKrisp compiles that way and has no setting
/// against it, so it is not checked there (F1.md §3).
#[test]
fn zero_plus_minus_zero_is_plus_zero() {
    if kosmickrisp() {
        println!("skipped: KosmicKrisp folds x + 0.0 (docs/waves/F1.md §3)");
        return;
    }
    check(&ADD_ZERO, &[0x8000_0000], &[0; 64]);
}

/// GCN's `v_mul_f32` gives -0 for -1 * +0 (IEEE 754 sign rule). Lane 0 multiplies by +0.
#[test]
fn minus_one_times_zero_is_minus_zero() {
    let expected: Vec<u32> = (0..64).map(|l| (-(l as f32)).to_bits()).collect();
    assert_eq!(expected[0], 0x8000_0000);
    check(&SCALED_LANE, &[(-1.0f32).to_bits()], &expected);
}
