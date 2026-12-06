//! `v_readlane_b32` of a lane `v_writelane_b32` kept, read where the two arms of an `if`/`else`
//! inside the writer's block meet again (GTA VI's `shaders.rpf@8d45eb9`): every lane on there
//! was on at the write, so the wave ran it. A write in one arm only is still refused. Wave 32,
//! a group of 32; `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::loaded_values::Thread;
use shader::{
    DispatchEntry, Error, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

/// The stores' V#, then the spilled word.
const RESOURCES: u32 = 0x8a;
const SPILLED: u32 = 0x1234_5678;

const WRITE: [u32; 2] = [0xd761_0001, 0x0201_0604]; // v_writelane_b32 v1, s4, 3

/// Lanes below 24 write lane 3, then lanes below 8 set v2 to 1; in the `else` arm lanes below
/// 16 set it to 2, the others skip to the join as the arm's empty lanes do. Three edges meet
/// there, which the rejoin rule doesn't fold back into the writer's block; the lane is read
/// back, and each lane stores it and v2 (0 when nothing set it).
fn words(write_in_the_if_arm: bool) -> Vec<u32> {
    let head = [
        0x7e04_0280, // v_mov_b32 v2, 0
        0x7da8_0098, // v_cmpx_gt_u32 24, v0
        0xbf88_0015, // s_cbranch_execz END
    ];
    let split = [0x7d88_0088, 0xbe8a_3c6a]; // v_cmp_gt_u32 vcc_lo, 8, v0; s_and_saveexec s10
    let tail = [
        0x8a7e_7e0a, // ELSE: s_andn2_b32 exec_lo, s10, exec_lo
        0xbf88_0004, // s_cbranch_execz JOIN
        0x7d88_0090, // v_cmp_gt_u32 vcc_lo, 16, v0
        0xbe8b_3c6a, // s_and_saveexec_b32 s11, vcc_lo
        0xbf88_0001, // s_cbranch_execz JOIN
        0x7e04_0282, // v_mov_b32 v2, 2
        0xd760_0005, // JOIN: v_readlane_b32 s5, v1, 3
        0x0201_0701,
        0x887e_0a7e, // s_or_b32 exec_lo, exec_lo, s10
        0x7e06_0205, // v_mov_b32 v3, s5
        0x3422_0083, // v_lshlrev_b32 v17, 3, v0
        0xe070_1000, // buffer_store_dword v3, v17, s[0:3], 0 offen
        0x8000_0311,
        0xe070_1004, // buffer_store_dword v2, v17, s[0:3], 0 offen offset:4
        0x8000_0211,
        0xbf81_0000, // END: s_endpgm
    ];
    let mut words = head.to_vec();
    match write_in_the_if_arm {
        false => {
            words.extend(WRITE);
            words.extend(split);
            // s_cbranch_execz ELSE; v_mov_b32 v2, 1
            words.extend([0xbf88_0001, 0x7e04_0281]);
        }
        true => {
            words.extend(split);
            words.extend([0xbf88_0003]); // s_cbranch_execz ELSE
            words.extend(WRITE);
            words.extend([0x7e04_0281]); // v_mov_b32 v2, 1
        }
    }
    words.extend(tail);
    words
}

fn binary(write_in_the_if_arm: bool) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0, 0, 0, 0, SPILLED]);
    registers.workgroup_size = [32, 1, 1];
    registers.wave_size = 32;
    let entry = DispatchEntry::of(Generation::Gfx10, RESOURCES);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    let code = words(write_in_the_if_arm);
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: code.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

#[test]
fn a_lane_read_where_the_arms_meet_is_the_spilled_word() {
    let module = compile_dispatch(&binary(false)).unwrap_or_else(|e| panic!("{e}"));
    let user = [0, 0, 0, 0, SPILLED];
    let memory = |_| 0;
    for thread in 0..24 {
        let stored = Thread::new(module.program(), thread, (&user, &[]), &memory).stored();
        let arm = [1, 2, 0][thread as usize / 8];
        assert_eq!(stored, [SPILLED, arm], "thread {thread}");
    }
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn a_lane_written_in_one_arm_only_is_refused() {
    let Err(Error::Decode { reason, .. }) = compile_dispatch(&binary(true)) else {
        panic!("a lane written in one arm was read where the arms meet");
    };
    assert!(
        reason.contains("written in a block this read may run without"),
        "{reason}"
    );
}
