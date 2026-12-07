//! A load that follows a store of the same thread in a gfx10 program: ordered after it by a
//! barrier of the thread's own accesses instead of refused. The device run is `gpu
//! gfx10_load_after_store`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::raw_program;
use shader::{Operation, compile_dispatch};

#[test]
fn a_gfx10_load_after_a_store_is_ordered_after_it() {
    let module = compile_dispatch(&raw_program::binary()).unwrap_or_else(|error| panic!("{error}"));
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("{message}");
    }
    let block = &module.program().block;
    let ordered = block
        .iter()
        .any(|effect| matches!(effect, Operation::Barrier { group: false, .. }));
    assert!(ordered, "{block:?}");
}
