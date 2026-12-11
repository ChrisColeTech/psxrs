//! An uneven loop with two ways out (`loop_exits_program.rs`): the top of the turn leaves by
//! `s_cbranch_execz`, the end by the fall-through of `s_cbranch_execnz`, taken by different
//! threads at different turns, and every thread stores after the loop. The IR (loops, effects,
//! shared memory) is evaluated for two waves of 64 and each thread's stores and the atomic's sum
//! are compared with the ISA's. A thread that left early must still make the store after the
//! loop: without the exit latches (`translate/iterate/latch.rs`) the predicate of an exit edge
//! made in the last turn is not its own, and it would not.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::group_effects::{self, evaluate};
use gfx10_support::loop_bcnt_program::{COUNTER, GROUP};
use gfx10_support::loop_exits_program;
use shader::compile_dispatch;

#[test]
fn threads_that_leave_by_either_exit_agree_with_the_isa() {
    let module = compile_dispatch(&loop_exits_program::binary()).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let program = module.program();
    assert!(group_effects::has_group_vote(program), "a group vote");
    // Both exits are latched: two loop variables besides the predicate, one per way out.
    let carried = program.loops.iter().map(|it| it.carried.len());
    assert!(
        carried.max().is_some_and(|most| most >= 3),
        "the exit latches"
    );
    let user = [0x10_0000, 0, 0x1000, 3 << 28];
    let found = evaluate(program, (GROUP as usize, &user, 64), 128);
    let (stores, added) = loop_exits_program::expected();
    assert_eq!(found.stores.len(), GROUP as usize);
    for (thread, own) in found.stores.iter().enumerate() {
        assert_eq!(*own, stores[thread], "thread {thread}");
    }
    assert_eq!(found.adds.get(&COUNTER).copied(), Some(added), "the sum");
    assert_eq!(found.adds.len(), 1);
}
