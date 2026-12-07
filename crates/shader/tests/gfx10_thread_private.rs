//! Shared memory each thread of a group uses alone between the program's barriers
//! (`translate/thread_private.rs`): a loop whose trips differ from thread to thread may write
//! it without a group barrier, which no thread could all reach. The device run is `gpu
//! gfx10_thread_private`. The program's words are `gfx10_support/thread_program.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use std::collections::BTreeMap;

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
fn overlapping_dwords_are_refused() {
    let error = module(&program::scaled(4)).expect_err("refused");
    assert!(error.contains("may turn more often"), "{error}");
    let module = module(&program::scaled(8)).expect("two dwords at 2 * element");
    assert_eq!(barriers(&module).0, 1, "the s_barrier");
}
