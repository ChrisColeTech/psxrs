//! `v_readlane_b32` of a value that differs between lanes (GTA VI's `60711e70`,
//! `readlane_program.rs`): the translation reads the wave's lane (`SubgroupOp::Lane`: a
//! broadcast in the subgroup, and in a wave of 64 the half that has the lane, through a
//! `Workgroup` array between two barriers, as `AnyInWave` does). Its IR, evaluated for the 64
//! threads of a group as the device runs it (`group_ir.rs`), stores what the console does (the
//! 64-lane interpreter, for waves of 64), in waves of 32 and of 64. What can't be read together
//! is refused by name. The device run is `gpu gfx10_readlane`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::{group_ir, readlane_program};
use shader::{SubgroupOp, ValueKind, compile_dispatch};

#[test]
fn the_rule_is_the_interpreter_s_for_a_wave_of_64() {
    let rule = readlane_program::expected(64);
    assert_eq!(readlane_program::interpreted(), rule);
}

#[test]
fn the_lane_read_s_ir_stores_what_the_console_does() {
    for wave in [32, 64] {
        let binary = readlane_program::binary(wave as u32);
        let module = compile_dispatch(&binary).unwrap_or_else(|e| panic!("waves of {wave}: {e}"));
        let reads = module
            .program()
            .values
            .iter()
            .filter(|it| matches!(it.kind, ValueKind::Subgroup(SubgroupOp::Lane(_), _)));
        assert_eq!(reads.count(), 4, "waves of {wave}");
        let stored = group_ir::stores_in_waves(module.program(), 64, &[0; 4], wave);
        let expected = readlane_program::expected(wave);
        for (thread, want) in expected.iter().enumerate() {
            let place = 48 * thread as u32;
            let got = [0, 4, 8, 12].map(|at| stored[thread][&(place + at)]);
            assert_eq!(got, *want, "waves of {wave}, thread {thread}");
        }
        assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    }
}

#[test]
fn a_lane_that_can_t_be_read_together_is_refused() {
    // A group of 32 threads: half a wave of 64, whose other half isn't there to be read.
    let mut binary = readlane_program::binary(64);
    binary.registers.workgroup_size = [32, 1, 1];
    let error = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(error.contains("may differ between lanes"), "{error}");
    // A dispatch that may end inside a group: a thread past it would miss the barrier.
    let mut binary = readlane_program::binary(64);
    if let Some(entry) = binary.registers.dispatch.as_mut() {
        entry.ends_inside_group = true;
    }
    let error = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(error.contains("may end inside a group"), "{error}");
}
