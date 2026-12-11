//! `v_readfirstlane_b32` in a wave of 64 whose lane 0 computed the value alone under `exec =
//! -exec` (`translate/gfx10/lanes/first.rs`, `ballot.rs`), in a group of 16 x 16. The IR is
//! evaluated for every thread and each must hold what its wave's lane 0 computed.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::lane_values::evaluated_at;
use gfx10_support::lane_zero_program::{self, HEIGHT, WIDTH};
use shader::{Operation, ValueKind, compile_dispatch};

#[test]
fn a_2d_group_reads_the_wave_s_lane_0_after_exec_is_negated() {
    let module = compile_dispatch(&lane_zero_program::binary()).unwrap_or_else(|e| panic!("{e}"));
    let program = module.program();
    let lane_reads = program.values.iter().filter(|value| {
        matches!(
            value.kind,
            ValueKind::FirstOn { .. } | ValueKind::Shuffle { .. } | ValueKind::Subgroup(..)
        )
    });
    assert_eq!(lane_reads.count(), 0);
    let stored = program.block.iter().find_map(|it| match it {
        Operation::StoreDword { value, .. } => Some(*value),
        _ => None,
    });
    let stored = stored.expect("a store");
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let found = evaluated_at(program, [x, y, 0], stored);
            assert_eq!(found, lane_zero_program::expected(x, y), "({x}, {y})");
        }
    }
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}
