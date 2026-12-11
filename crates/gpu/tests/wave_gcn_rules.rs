//! GCN rules the wave model broke, which the lane path's comparison found (docs/waves/W1c.md
//! §4, W-1 to W-3; docs/waves/S1.md, W-5 and W-6). Each program (`llvm-mc -mcpu=bonaire`) runs as one 64-lane wave and every
//! lane stores one word at `4 * lane`. Opt-in: `PSXRS_VULKAN=1`.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_images.rs"]
mod wave_images;
#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use wave_memory::{GUEST, Memory, enabled};

/// `v_lshlrev_b32 v3, 2, v0`; `buffer_store_dword v2, v3, s[0:3], 0 offen`; `s_endpgm`.
const STORE_V2: [u32; 4] = [0x3406_0082, 0xe070_1000, 0x8000_0203, 0xbf81_0000];

/// Runs `body` then `STORE_V2` with `user` after the output V# in s[0:3]; each lane's word.
fn run(body: &[u32], user: &[u32], memory: &Memory) -> Option<Vec<u32>> {
    if !enabled() {
        return None;
    }
    let words: Vec<u32> = body.iter().chain(&STORE_V2).copied().collect();
    let mut sgprs = wave_programs::buffer(GUEST, 0x1000);
    sgprs.extend(user);
    let resources = (sgprs.len() as u32) << 1;
    let binary = wave_programs::program(&words, sgprs);
    gpu::execute_wave(&binary, resources, [1, 1, 1], memory)
        .unwrap_or_else(|error| panic!("{error:?}"));
    Some(memory.read(64))
}

/// W-3: `v_and_b32 v1, 1, v0`; `v_cmp_eq_u32_e64 s[18:19], 1, v1`; `s_barrier`;
/// `v_cndmask_b32_e64 v2, 0, 1, s[18:19]`. The compare writes every lane's bit of s[18:19],
/// so each lane reads back its own: odd lanes 1. A mask only a vector instruction reads, in
/// SGPRs a half's lanes share, once kept the last lane's bit alone (seen past the barrier).
#[test]
fn a_compare_into_sgprs_keeps_every_lanes_bit() {
    let body = [
        0x3602_0081,
        0xd184_0012,
        0x0002_0281,
        0xbf8a_0000,
        0xd200_0002,
        0x0049_0280,
    ];
    let Some(found) = run(&body, &[], &Memory::new()) else {
        return;
    };
    let expected: Vec<u32> = (0..64).map(|lane| lane & 1).collect();
    assert_eq!(found, expected);
}

/// W-2: `s_buffer_load_dword s8, s[4:7], 0x4`; `s_waitcnt lgkmcnt(0)`; `v_mov_b32 v2, s8`.
/// The V# has a stride of 16 and 2 records: byte 16 is inside its 32 bytes (`stride *
/// num_records`), not past its record count.
#[test]
fn a_scalar_buffer_load_is_bounded_by_stride_times_records() {
    let mut memory = Memory::new();
    let table = GUEST + 0x800;
    memory.put(table + 16, 0x1234_5678);
    let mut descriptor = wave_programs::buffer(table, 2);
    descriptor[1] |= 16 << 16;
    let body = [0xc204_0504, 0xbf8c_007f, 0x7e04_0208];
    let Some(found) = run(&body, &descriptor, &memory) else {
        return;
    };
    assert_eq!(found, vec![0x1234_5678; 64]);
}

/// W-5: `v_cvt_f32_u32 v1, v0`; `v_mov_b32_e64 v2, -v1` (`d3020002 20000101`, the form First
/// Light's `9d7fe9cd` has at 0x4c0; LLVM's assembler takes no modifier on it). VOP3's negate
/// acts on every source (Sea Islands ISA, VOP3 NEG), so each lane stores `-lane`.
#[test]
fn a_long_move_negates_its_source() {
    let body = [0x7e02_0d00, 0xd302_0002, 0x2000_0101];
    let Some(found) = run(&body, &[], &Memory::new()) else {
        return;
    };
    let expected: Vec<u32> = (0..64).map(|lane| (-(lane as f32)).to_bits()).collect();
    assert_eq!(found, expected);
}

/// W-5: `v_cvt_f32_u32 v1, v0`; `v_and_b32 v3, 1, v0`; `v_cmp_eq_u32_e64 s[18:19], 1, v3`;
/// `v_sub_f32 v4, 0, v1`; `v_cndmask_b32_e64 v2, -v1, |v4|, s[18:19]`. Even lanes take
/// `-lane`, odd lanes `|-lane|`: the modifiers act on the selected words.
#[test]
fn a_long_conditional_move_applies_its_modifiers() {
    let body = [
        0x7e02_0d00,
        0x3606_0081,
        0xd184_0012,
        0x0002_0681,
        0x0808_0280,
        0xd200_0202,
        0x204a_0901,
    ];
    let Some(found) = run(&body, &[], &Memory::new()) else {
        return;
    };
    let value = |lane: u32| {
        if lane & 1 == 1 {
            lane as f32
        } else {
            -(lane as f32)
        }
    };
    let expected: Vec<u32> = (0..64).map(|lane| value(lane).to_bits()).collect();
    assert_eq!(found, expected);
}

/// W-6: `buffer_load_format_x v2, v0, s[4:7], 0 idxen`; `s_waitcnt vmcnt(0)`, through a V#
/// of data format 16 UINT and stride 2: element `l` is bytes `2l` and `2l + 1`, the high half
/// of its dword for odd `l`. The wave model once read every element from bit 0 of its dword.
#[test]
fn a_sixteen_bit_element_reads_its_own_two_bytes() {
    let mut memory = Memory::new();
    let table = GUEST + 0x800;
    let word = |i: u32| (0x8000 + 2 * i + 1) << 16 | (0x4000 + 2 * i);
    for i in 0..32 {
        memory.put(table + 4 * u64::from(i), word(i));
    }
    let descriptor = [table as u32, 2 << 16, 64, 4 | 4 << 12 | 2 << 15];
    let body = [0xe000_2000, 0x8001_0200, 0xbf8c_0f70];
    let Some(found) = run(&body, &descriptor, &memory) else {
        return;
    };
    let expected: Vec<u32> = (0..64)
        .map(|l| (word(l / 2) >> (16 * (l & 1))) & 0xffff)
        .collect();
    assert_eq!(found, expected);
}

/// W-1: `v_mov_b32 v1, s4`; `v_mov_b32 v4, s5`; `v_mad_f32 v2, v1, v1, v4`, with s4 = 1 +
/// 2^-12 and s5 = -(1 + 2^-11). `v_mad_f32` rounds its product (it is not `v_fma_f32`): 1 +
/// 2^-11 + 2^-24 rounds (to even) to 1 + 2^-11, so the sum is 0; fused, it would be 2^-24.
/// Since F1 (docs/waves/F1.md) the module carries `NoContraction` only on a device that
/// fuses; on MoltenVK the product is `fma(l, r, -0.0)` under Metal's safe math, and this test
/// is what showed safe math alone is not enough (the product and sum are one MSL expression).
#[test]
fn a_product_rounds_before_the_next_sum() {
    let (a, c) = (1.0f32 + 2f32.powi(-12), -(1.0f32 + 2f32.powi(-11)));
    let body = [0x7e02_0204, 0x7e08_0205, 0xd282_0002, 0x0412_0301];
    let Some(found) = run(&body, &[a.to_bits(), c.to_bits()], &Memory::new()) else {
        return;
    };
    assert_eq!(found, vec![0; 64]);
}
