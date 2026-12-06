//! `v_readfirstlane_b32` of a value that differs between lanes (`translate/gfx10/lanes.rs`):
//! a wave of 32 in a compute program reads the first invocation that is on; a wave of 64 and a
//! pixel program stay refused. The device run is `gpu gfx10_first_lane`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::first_lane_program::{self, OFF_BELOW};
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

#[test]
fn a_wave_of_64_and_a_pixel_program_are_refused() {
    let reason = refused(compile_dispatch(&first_lane_program::binary(64)));
    assert!(reason.contains("may differ between lanes"), "{reason}");
    // v_cvt_u32_f32 v1, v2 (the pixel's x); v_readfirstlane_b32 s4, v1; v_mov_b32 v0, s4.
    let body = [0x7e02_0f02, 0x7e08_0501, 0x7e00_0204];
    let reason = refused(compile(&exporting(&body)));
    assert!(reason.contains("may differ between lanes"), "{reason}");
}
