#![allow(clippy::expect_used)]

//! Jumps, conditional execution and rewinds, and their patches. The expected words are written
//! out from the references' layouts (rps5e `agc/builders.rs`, `agc/patch.rs`).

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{PACKETS, agc};

const DCB_JUMP: &str = "xSAR0LTcRKM";
const ACB_JUMP: &str = "e1DFTg+Sd8U";
const JUMP_TARGET: &str = "Ikfdt-rIqCE";
const DCB_COND: &str = "BIPexNBSGog";
const ACB_COND: &str = "qyM2bxYFPAk";
const COND_END: &str = "ORWsxIbk4TE";
const ASYNC_COND_END: &str = "k-JpyR2dYAM";
const DCB_REWIND: &str = "zfcxg-ewMK8";
const ACB_REWIND: &str = "DwICrVxerkY";
const REWIND_STATE: &str = "ziVA3whp3p4";
const INVALID_PACKET: u64 = 0x8a6c_000c;

#[test]
fn jumps_call_or_chain() {
    let agc = agc(0x100, 0);
    let target = 0x12_3456_789b;
    let call = [0xc002_3f00, 0x3456_7898, 0x12, 0x2f20_0010];
    agc.builds(DCB_JUMP, &[0, 2, target, 0x10], &call);
    let chain = [0xc002_3f00, 0x3456_7898, 0x12, 0x0f3f_ffff];
    agc.builds(DCB_JUMP, &[3, 4, target, 0xff_ffff], &chain);
    let compute = [0xc002_3f00, 0x3456_7898, 0x12, 0x1f90_0020];
    agc.builds(ACB_JUMP, &[1, target, 0x20], &compute);
}

#[test]
fn a_jump_patch_keeps_the_mode() {
    let agc = agc(0x100, 0);
    let at = agc.builds(
        DCB_JUMP,
        &[1, 0, 0x2000, 8],
        &[0xc002_3f00, 0x2000, 0, 0x0f30_0008],
    );
    agc.put(at + 4, &[0x2002]);
    assert_eq!(agc.call(JUMP_TARGET, &[at, 3, 0x7_0000_4004, 0x40]), Ok(0));
    assert_eq!(agc.words(at, 4), [0xc002_3f00, 0x4006, 7, 0x3f30_0040]);
    let other = PACKETS + 0x200;
    agc.put(other, &[0xc000_4200, 0]);
    assert_eq!(
        agc.call(JUMP_TARGET, &[other, 0, 0x4000, 1]),
        Ok(INVALID_PACKET)
    );
    assert_eq!(
        agc.call(JUMP_TARGET, &[0, 0, 0x4000, 1]),
        Ok(INVALID_PACKET)
    );
    assert_eq!(agc.words(other, 2), [0xc000_4200, 0], "left alone");
}

#[test]
fn conditional_execution_skips_to_its_end() {
    let agc = agc(0x100, 0);
    let words = [0xc003_2200, 0x5000_1230, 0x9, 0, 0x3fff];
    let at = agc.builds(DCB_COND, &[0x9_5000_1233, 0x7_ffff], &words);
    agc.builds(ACB_COND, &[0x9_5000_1233, 0x7_ffff], &words);
    // The end is 12 words after the packet's.
    assert_eq!(agc.call(COND_END, &[at, at + 4 * (5 + 12)]), Ok(0));
    assert_eq!(agc.words(at + 16, 1), [12]);
    assert_eq!(agc.call(ASYNC_COND_END, &[at, at + 4 * 5]), Ok(0));
    assert_eq!(agc.words(at + 16, 1), [0]);
    let jump = agc.builds(
        DCB_JUMP,
        &[0, 0, 0x2000, 8],
        &[0xc002_3f00, 0x2000, 0, 0x0f20_0008],
    );
    assert_eq!(agc.call(COND_END, &[jump, jump + 40]), Ok(INVALID_PACKET));
}

#[test]
fn rewinds_and_their_valid_bit() {
    let agc = agc(0x100, 0);
    let held = agc.builds(DCB_REWIND, &[0], &[0xc000_5900, 0]);
    agc.builds(DCB_REWIND, &[3], &[0xc000_5900, 0x8000_0000]);
    agc.builds(ACB_REWIND, &[0x100, 0x101], &[0xc000_5900, 0x0100_0000]);
    agc.put(held + 4, &[0x0100_0007]);
    assert_eq!(agc.call(REWIND_STATE, &[held, 1]), Ok(0));
    assert_eq!(agc.words(held + 4, 1), [0x8100_0007], "only the valid bit");
    assert_eq!(agc.call(REWIND_STATE, &[held, 2]), Ok(0));
    assert_eq!(agc.words(held + 4, 1), [0x0100_0007]);
    let stall = PACKETS + 0x200;
    agc.put(stall, &[0xc000_4200, 0]);
    assert_eq!(agc.call(REWIND_STATE, &[stall, 1]), Ok(INVALID_PACKET));
    assert_eq!(agc.call(REWIND_STATE, &[0, 1]), Ok(INVALID_PACKET));
}
