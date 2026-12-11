//! The lane path's lowerings of docs/16 §3's refusals (docs/waves/W2c.md §2): each shape
//! compiles on the lane path and validates. The device runs, against GCN and the wave model,
//! are in `gpu`'s `lane_lowering.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{DispatchModule, Operation, UntypedFormat, compile_lane};
use support::lane_programs::binary;
use support::wave_programs::{
    LOOP_RESOURCES, PACKED_LOAD, PACKED_RESOURCES, SAME_ADDRESS, STORE_RESOURCES, UNEVEN_LOOP,
    buffer, typed_buffer,
};

const AT: u64 = 0x1000_0000;

fn compiles(words: &[u32], user: Vec<u32>, resources: u32, group: [u32; 3]) -> DispatchModule {
    let binary = binary(words, user, resources, group);
    let module = compile_lane(&binary).unwrap_or_else(|error| panic!("{error}"));
    support::spirv_val(module.words_to_validate());
    module
}

fn group_barriers(module: &DispatchModule) -> usize {
    let block = &module.program().block;
    let barrier = |it: &&Operation| matches!(it, Operation::Barrier { group: true, .. });
    block.iter().filter(barrier).count()
}

#[test]
fn an_uneven_loop_reading_the_other_half_through_lds_compiles() {
    compiles(&UNEVEN_LOOP, buffer(AT, 0x1000), LOOP_RESOURCES, [64, 1, 1]);
    compiles(
        &UNEVEN_LOOP,
        buffer(AT, 0x1000),
        LOOP_RESOURCES,
        [256, 1, 1],
    );
}

/// A formatted load is compiled with the planning format and names its V#; given the V#'s
/// format it compiles again for it (the dispatch reads word 3, `compute_lane_run.rs`): here
/// 32_32_32_32 float. A packed format (10_11_11) still refuses, and the dispatch goes to the
/// wave model.
#[test]
fn a_formatted_load_compiles_for_planning_then_for_its_v_sharp() {
    let packed = typed_buffer(AT + 0x1000, 0x100, (14, 7));
    let user = [buffer(AT, 0x1000), packed.clone()].concat();
    let planned = compiles(&PACKED_LOAD, user.clone(), PACKED_RESOURCES, [64, 1, 1]);
    assert_eq!(planned.program().untyped.len(), 1, "the load's V# path");
    let mut formatted = binary(&PACKED_LOAD, user, PACKED_RESOURCES, [64, 1, 1]);
    let format = UntypedFormat::of_gfx7(packed[3]).expect("a 32_32_32_32 float format");
    formatted.registers.untyped_formats = vec![format];
    let module = compile_lane(&formatted).unwrap_or_else(|error| panic!("{error}"));
    support::spirv_val(module.words_to_validate());
    let packed = typed_buffer(AT + 0x1000, 0x100, (6, 7));
    let format = UntypedFormat::of_gfx7(packed[3]).expect("a 10_11_11 float format");
    formatted.registers.untyped_formats = vec![format];
    let refused = compile_lane(&formatted).expect_err("no packed rule");
    assert!(refused.to_string().contains("data format 6"), "{refused}");
}

/// Stores land in the device's order, one per lane, as shadPS4's do (docs/waves/L1-GFX7.md
/// §5, §6; was W2c's L-1 ordering: two group barriers and each same-address store twice): the
/// three stores are three effects and no barrier, in a wave of 64 or 32.
#[test]
fn same_address_stores_are_each_lanes_own_with_no_barrier() {
    for group in [[64, 1, 1], [32, 1, 1]] {
        let module = compiles(&SAME_ADDRESS, buffer(AT, 0x1000), STORE_RESOURCES, group);
        assert_eq!(group_barriers(&module), 0);
        let stores = (module.program().block.iter())
            .filter(|it| matches!(it, Operation::StoreDword { .. }))
            .count();
        assert_eq!(stores, 3, "each store once");
    }
}
