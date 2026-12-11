//! An uneven loop with an `s_bcnt1` of a mask made in it, a `v_readlane`, a read of a
//! neighbour's shared-memory dword (the translator's own group barrier), a store and a buffer
//! atomic (`loop_bcnt_program.rs`): the IR is evaluated for every thread of two waves of 64, the
//! loop turning until no thread of the group wants another turn, and each thread's stores and
//! the atomic's sum are compared with the ISA's. A thread that is done must not store or add.
//! The rules it needs (`translate/exec_masked.rs`, `carry.rs` `group_again`, `shared.rs`) each
//! have a test here that fails without it.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::group_effects::{self, evaluate};
use gfx10_support::loop_bcnt_program::{self, COUNTER, GROUP};
use shader::{Operation, compile_dispatch};

#[test]
fn the_loop_agrees_with_the_isa_thread_by_thread() {
    let module = compile_dispatch(&loop_bcnt_program::binary()).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let program = module.program();
    assert!(group_effects::has_group_vote(program), "a group vote");
    // The shared-memory read in the loop got a group barrier of the translator's.
    let barriers = program
        .block
        .iter()
        .filter(|it| matches!(it, Operation::Barrier { group: true, .. }));
    assert!(barriers.count() >= 1, "a group barrier");
    // The V# the dispatch gives its buffer (`support/dispatch.rs`): a raw buffer of 4 KiB.
    let user = [0x10_0000, 0, 0x1000, 3 << 28];
    let found = evaluate(program, (GROUP as usize, &user, 64), 128);
    let (stores, added) = loop_bcnt_program::expected();
    assert_eq!(found.stores.len(), GROUP as usize);
    for (thread, own) in found.stores.iter().enumerate() {
        assert_eq!(*own, stores[thread], "thread {thread}");
    }
    assert_eq!(
        found.adds.get(&COUNTER).copied(),
        Some(added),
        "the atomic's sum"
    );
    assert_eq!(found.adds.len(), 1);
}
