//! Shared memory each thread of a group uses alone between the program's barriers
//! (`translate/thread_private.rs`): a loop whose trips differ from thread to thread may write
//! it without a group barrier, which no thread could all reach. The device run is `gpu
//! gfx10_thread_private`. The program's words are `gfx10_support/thread_program.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use std::collections::BTreeMap;

use gfx10_support::barrier_program as barrier;
use gfx10_support::thread_ir;
use gfx10_support::thread_program::{self as program, COUNT, GROUP};
use shader::{DispatchModule, Operation, compile_dispatch};

/// `(group, own)` barriers.
fn barriers(module: &DispatchModule) -> (usize, usize) {
    let block = &module.program().block;
    let count = |group: bool| {
        let found = block.iter().filter(|operation| {
            matches!(operation, Operation::Barrier { group: found, .. } if *found == group)
        });
        found.count()
    };
    (count(true), count(false))
}

fn module(words: &[u32]) -> Result<DispatchModule, String> {
    compile_dispatch(&program::binary(words)).map_err(|error| error.to_string())
}

/// Only the program's own `s_barrier` is a group barrier; the loop's stores, which the
/// lockstep rule orders, wait for the thread's own accesses only. The module validates.
#[test]
fn a_loop_of_private_dwords_needs_no_group_barrier() {
    let module = module(&program::WORDS).expect("accepted");
    let (group, own) = barriers(&module);
    assert_eq!(group, 1, "the s_barrier");
    assert!(own >= 1, "{own} barriers of the thread's own");
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("{message}");
    }
}

/// The IR, thread by thread: every dword is touched by one thread only, and the writes are the
/// elements' first two dwords, 3 * element and 3 * element + 1, of the elements each thread
/// takes.
#[test]
fn no_two_threads_touch_one_dword() {
    let module = module(&program::WORDS).expect("accepted");
    let mut owners: BTreeMap<u32, u32> = BTreeMap::new();
    for thread in 0..GROUP {
        let touched = thread_ir::touched(module.program(), thread, &program::user());
        // Each element is written (three dwords) and read (two) once; a thread whose turn is
        // past the count reads once more where it holds no element (the read is a value, not
        // an effect under the thread's predicate).
        let elements = (thread..COUNT).step_by(GROUP as usize).count();
        assert_eq!(touched.len(), elements * 5 + 2, "thread {thread}");
        for dword in touched {
            let element = dword / 3;
            assert!(dword % 3 < 2, "thread {thread}: dword {dword}");
            assert_eq!(element % GROUP, thread, "dword {dword}");
            assert_eq!(
                *owners.entry(dword).or_insert(thread),
                thread,
                "dword {dword}"
            );
        }
    }
    for element in 0..COUNT {
        for dword in [3 * element, 3 * element + 1] {
            assert_eq!(
                owners.get(&dword),
                Some(&(element % GROUP)),
                "dword {dword}"
            );
        }
    }
}

/// A thread's dwords closer than the factor stay apart, so four bytes an element with two
/// dwords written each is refused, and eight is accepted.
#[test]
fn overlapping_dwords_need_the_group_to_turn_the_loop_together() {
    // Threads that share a dword of shared memory get a barrier of the translator's own in
    // the loop, which some threads leave early: the loop turns until none wants another turn
    // (`translate/carry.rs`, `group_again`; a refusal before; shape only, the loop alone is
    // proved by `gfx10_loop_bcnt`).
    let compiled = module(&program::scaled(4)).expect("a loop that turns together");
    let program = compiled.program();
    assert!(program.loops.iter().any(|it| matches!(
        program.values[it.again.0 as usize].kind,
        shader::ValueKind::Subgroup(shader::SubgroupOp::AnyInGroup, _)
    )));
    let module = module(&program::scaled(8)).expect("two dwords at 2 * element");
    assert_eq!(barriers(&module).0, 1, "the s_barrier");
}

/// GTA VI's next stretch of `dbbd3d1`: the read of the first lane's divide-by-constant, behind
/// two `v_cmpx` skips written under the EXEC it still has, and a scalar-counted loop with a
/// group barrier after the uneven one. Run on the device in `gpu gfx10_thread_private`.
#[test]
fn a_first_lane_read_under_the_exec_of_its_write_and_a_barrier_loop_after_an_uneven_one() {
    let module = module(&barrier::WORDS).expect("accepted");
    // The program's own three `s_barrier`s are its only group barriers: the reads of its
    // loop follow no write there.
    assert_eq!(barriers(&module).0, 3);
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("{message}");
    }
}

/// The same module's IR, thread by thread (every thread's own EXEC, the first lane's value
/// taken as the value every lane wrote): each thread stores what the program computes, where
/// the first loop left each element's dwords `7 * element + 1` and `-1`.
#[test]
fn the_first_lane_read_gives_every_thread_the_quotient() {
    let module = module(&barrier::WORDS).expect("accepted");
    let memory = |dword: u32| match (dword / 3 < COUNT, dword % 3) {
        (true, 0) => 7 * (dword / 3) + 1,
        (true, 1) => u32::MAX,
        _ => 0,
    };
    for thread in 0..GROUP {
        let user = barrier::user();
        let stores = thread_ir::stores(module.program(), thread, &user, &memory);
        // A thread past the limit stores 0 (its sum was never added to).
        assert_eq!(
            stores,
            [(4 * thread, barrier::expected(thread))],
            "thread {thread}"
        );
    }
}

/// With EXEC made all-on again between the write and the read, a lane that is on never ran the
/// write: the rule doesn't apply, and the read is refused.
#[test]
fn a_first_lane_read_after_exec_widened_is_refused() {
    let error = module(&barrier::widened()).expect_err("refused");
    assert!(error.contains("may differ between lanes"), "{error}");
}
