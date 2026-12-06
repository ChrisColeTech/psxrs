//! `v_readfirstlane_b32` of a value that differs between lanes (`translate/gfx10/lanes.rs`):
//! a wave of 32 in a compute or pixel program reads the first invocation that is on; a wave of
//! 64 stays refused. The device run is `gpu gfx10_first_lane`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::first_lane_program::{self, OFF_BELOW};
use gfx10_support::lane_values;
use gfx10_support::pixel::exporting;
use shader::{Error, ValueKind, compile, compile_dispatch};

#[test]
fn a_wave_of_32_reads_the_first_lane_that_is_on() {
    let module =
        compile_dispatch(&first_lane_program::binary(32)).unwrap_or_else(|e| panic!("{e}"));
    let values = module.program().values.iter();
    let firsts = values.filter(|value| matches!(value.kind, ValueKind::FirstOn { .. }));
    assert_eq!(firsts.count(), 1);
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
    // Lanes 0 to 7 are off: the first wave reads lane 8, the second its own first lane.
    assert_eq!(first_lane_program::expected(5, 32), 3 * OFF_BELOW);
    assert_eq!(first_lane_program::expected(40, 32), 3 * 32);
}

fn refused(result: Result<impl Sized, Error>) -> String {
    let Err(Error::Decode { reason, .. }) = result else {
        panic!("compiled");
    };
    reason
}

/// v_cvt_u32_f32 v1, v2 (the pixel's x); v_readfirstlane_b32 s4, v1; v_mov_b32 v0, s4.
const PIXEL_BODY: [u32; 3] = [0x7e02_0f02, 0x7e08_0501, 0x7e00_0204];

#[test]
fn a_wave_of_64_is_refused() {
    let reason = refused(compile_dispatch(&first_lane_program::binary(64)));
    assert!(reason.contains("may differ between lanes"), "{reason}");
    let reason = refused(compile(&exporting(&PIXEL_BODY)));
    assert!(reason.contains("may differ between lanes"), "{reason}");
}

/// With every lane on, a wave of 64 of a group program reads its lane 0: the value computed
/// again with lane 0's thread number (`lanes/first.rs`), no subgroup operation. It was refused
/// before as "may differ between lanes". The device run is `gpu gfx10_first_lane`.
#[test]
fn a_wave_of_64_with_every_lane_on_reads_its_lane_0() {
    let module =
        compile_dispatch(&first_lane_program::binary_all_on()).unwrap_or_else(|e| panic!("{e}"));
    let values = module.program().values.iter();
    let lane_reads = values.filter(|value| {
        matches!(
            value.kind,
            ValueKind::FirstOn { .. } | ValueKind::Shuffle { .. }
        )
    });
    assert_eq!(lane_reads.count(), 0);
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

/// Lanes 0-7 skip a write, then EXEC is every lane again: lane 0 of the first wave keeps its
/// old value, of the second the written one. The value each thread stores, from the IR, is its
/// wave's lane 0's (`compute_entry` refused this before batch 17). Also on the device.
#[test]
fn a_wave_of_64_reads_lane_0_as_lane_0_wrote_it() {
    let module =
        compile_dispatch(&first_lane_program::binary_restored()).unwrap_or_else(|e| panic!("{e}"));
    let program = module.program();
    let stored = program.block.iter().find_map(|it| match it {
        shader::Operation::StoreDword { value, .. } => Some(*value),
        _ => None,
    });
    let stored = stored.expect("a store");
    for thread in [0, 3, 8, 63, 64, 65, 127] {
        let found = lane_values::evaluated(program, thread, stored);
        assert_eq!(
            found,
            first_lane_program::expected_restored(thread),
            "{thread}"
        );
    }
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

/// A pixel program's wave of 32 reads the first invocation on in its device subgroup (the
/// lead's decision of 2026-12-05).
#[test]
fn a_pixel_wave_of_32_reads_the_first_invocation_that_is_on() {
    let mut binary = exporting(&PIXEL_BODY);
    binary.registers.wave_size = 32;
    let compiled = compile(&binary).unwrap_or_else(|error| panic!("{error}"));
    let values = compiled.ir.values.iter();
    let firsts = values.filter(|value| matches!(value.kind, ValueKind::FirstOn { .. }));
    assert_eq!(firsts.count(), 1);
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("spirv-val: {message}");
    }
}
