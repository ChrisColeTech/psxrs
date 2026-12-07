//! A lane mask read as words (`translate/gfx10/lanes/ballot.rs`): the lowest lane of a mask, a
//! one-hot mask made from it, EXEC negated, in waves of 32 and 64. The IR is evaluated for every
//! thread of a group as the device runs it (`group_ir.rs`) and every stored dword is compared
//! with what the ISA gives (`elect_program.rs`), for masks with several lanes, one, and none.
//! The device run is `gpu gfx10_elect`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::elect_program::{self, binary, expected};
use gfx10_support::group_ir;
use shader::compile_dispatch;

/// The limits: 2 leaves lanes 3 to 7 of each 8, 6 leaves lane 7, 7 leaves none.
const LIMITS: [u32; 3] = [2, 6, 7];

#[test]
fn the_lowest_lane_and_negated_exec_agree_with_the_isa() {
    for (wave, threads) in [(32, 32), (32, 64), (64, 64), (64, 128)] {
        for limit in LIMITS {
            let module = compile_dispatch(&binary(wave, threads, limit))
                .unwrap_or_else(|error| panic!("wave {wave}, limit {limit}: {error}"));
            assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
            let stored = group_ir::stores_in_waves(
                module.program(),
                threads as usize,
                &[0; 4],
                wave as usize,
            );
            let wanted = expected(wave, threads, limit);
            for (thread, found) in stored.iter().enumerate() {
                for (at, word) in elect_program::STORED.iter().enumerate() {
                    let want = wanted[12 * thread + at].expect("a stored dword");
                    let got = found.get(&(4 * (12 * thread + at) as u32)).copied();
                    assert_eq!(
                        got,
                        Some(want),
                        "wave {wave}, {threads} threads, limit {limit}: thread {thread} v{word}"
                    );
                }
            }
        }
    }
}
