//! `ds_cmpst_rtn_b32`: the interpreter's answers, and that the module validates. The device
//! run against the 64-lane interpreter is `gpu gfx10_shared_swap`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::swap_program::{self, GROUP, NEW, RESOURCES};
use shader::compile_dispatch;

/// An even thread's dword equals its comparand, so it swaps; an odd one's doesn't. Each finds
/// its own number first.
#[test]
fn the_interpreter_swaps_only_where_the_comparand_matches() {
    let found = swap_program::expected();
    assert_eq!(found.len(), 2 * GROUP as usize);
    for lane in 0..GROUP {
        let (old, now) = (found[2 * lane as usize], found[2 * lane as usize + 1]);
        assert_eq!(old, lane, "lane {lane} found");
        let swapped = if lane % 2 == 0 { NEW + lane } else { lane };
        assert_eq!(now, swapped, "lane {lane} holds");
    }
}

#[test]
fn a_compare_and_swap_of_shared_memory_compiles_and_validates() {
    let module = compile_dispatch(&swap_program::binary(RESOURCES));
    let module = module.unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("{message}");
    }
}
