//! The B-0 probe: the five x86-64 shapes lowered to arm64, held against their documented AArch64
//! encodings and against Lane A's lifted C for the same bytes (docs/13 §5.2). The comparison is
//! opt-in (`PSXRS_LIFT_PROBE`), Mac-only, and needs `xcrun clang`; the encoding checks run always.
#![allow(clippy::expect_used)]

#[path = "arm64_probe/harness.rs"]
mod harness;

use iced_x86::{Decoder, DecoderOptions, Instruction};
use relinker::arm64::translate;

fn decode(bytes: &[u8], ip: u64) -> Instruction {
    let mut decoder = Decoder::with_ip(64, bytes, ip, DecoderOptions::NONE);
    let instruction = decoder.decode();
    assert!(!instruction.is_invalid(), "fixture did not decode");
    instruction
}

#[test]
fn add_r64_r64_lowers_to_adds_shifted_register() {
    // add rdi, rsi -> adds x0, x0, x1 = 0xab010000 (sf=1, S=1, ADD, Rn=x0, Rm=x1, Rd=x0).
    let bytes = translate(&decode(&[0x48, 0x01, 0xF7], 0x1000), "probe").expect("add lowers");
    assert_eq!(bytes, [0x00, 0x00, 0x01, 0xAB]);
}

#[test]
fn load_mov_r64_from_r64_plus_disp_lowers_to_ldr() {
    // mov rax, [rdx] -> ldr x0, [x2] = 0xf9400040.
    let bytes = translate(&decode(&[0x48, 0x8B, 0x02], 0x1000), "probe").expect("load lowers");
    assert_eq!(bytes, [0x40, 0x00, 0x40, 0xF9]);

    // mov rax, [rdx+8] -> ldr x0, [x2, #8] = 0xf9400440 (imm12 = 1 at bits 21:10).
    let bytes =
        translate(&decode(&[0x48, 0x8B, 0x42, 0x08], 0x1000), "probe").expect("load lowers");
    assert_eq!(bytes, [0x40, 0x04, 0x40, 0xF9]);
}

#[test]
fn store_mov_to_r64_plus_disp_lowers_to_str() {
    // mov [rdx], rdi -> str x0, [x2] = 0xf9000040.
    let bytes = translate(&decode(&[0x48, 0x89, 0x3A], 0x1000), "probe").expect("store lowers");
    assert_eq!(bytes, [0x40, 0x00, 0x00, 0xF9]);
}

#[test]
fn je_rel8_lowers_to_b_eq() {
    // je +2 (next ip 0x1002) targets 0x1004 -> imm19 = 1 -> b.eq = 0x54000020.
    let bytes = translate(&decode(&[0x74, 0x02], 0x1000), "probe").expect("je lowers");
    assert_eq!(bytes, [0x20, 0x00, 0x00, 0x54]);
}

#[test]
fn call_lowers_to_bl_and_ret_lowers_to_ret() {
    // call at 0x2000 targeting 0x2100 -> imm26 = 64 -> bl = 0x94000040.
    let bytes =
        translate(&decode(&[0xE8, 0xFB, 0x00, 0x00, 0x00], 0x2000), "probe").expect("call lowers");
    assert_eq!(bytes, [0x40, 0x00, 0x00, 0x94]);

    // ret -> ret x30 = 0xd65f03c0.
    let bytes = translate(&decode(&[0xC3], 0x3000), "probe").expect("ret lowers");
    assert_eq!(bytes, [0xC0, 0x03, 0x5F, 0xD6]);
}

#[test]
fn shapes_outside_the_five_refuse_by_name() {
    // `sub` has no lowering yet, and `add rax, rbx` uses a register outside the probe's map.
    let sub = translate(&decode(&[0x48, 0x29, 0xF7], 0x1000), "probe");
    assert!(sub.is_err());
    assert_eq!(sub.expect_err("sub refused").field, "arm64 lowering");

    let rbx = translate(&decode(&[0x48, 0x01, 0xD8], 0x1000), "probe");
    assert!(rbx.is_err());
    assert_eq!(
        rbx.expect_err("rbx refused").field,
        "arm64 lowering register"
    );
}

/// The falsifier: the emitted arm64 matches Lane A's lifted C for the same bytes, over edge and
/// random inputs, with zero field mismatches and zero sanitizer reports (docs/13 §5.2).
#[test]
fn the_lowerings_match_lane_a() {
    harness::run().expect("the B-0 comparison against Lane A's lifted C");
}
