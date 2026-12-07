//! Every range check a gfx10 V# defines against a stride, for a dispatch's buffer accesses
//! (`model/dispatch_descriptors.rs`): which the dispatch check takes and which it refuses. A
//! store of one dword at `4 * thread` (`gfx10_support/range_program.rs`, 64 threads, 256
//! bytes) into a buffer of 4,096 bytes. Run on the device in `gpu gfx10_range_checks`.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::range_program::{self, STORED_BYTES, records};
use shader::{DispatchSize, compile_dispatch};
use support::dispatch::{self, BUFFER_BYTES};

/// The dispatch check's answer for a V# of `stride`, range check `check` and `count` records.
fn answer(indexed: bool, (stride, check, count): (u32, u32, u32)) -> Result<(), String> {
    let module = compile_dispatch(&range_program::binary(indexed)).expect("compiles");
    let size = DispatchSize::Groups([1; 3]);
    let shape = (stride, check, count);
    let run = dispatch::run_shaped(&module, size, &[0; 4], shape, |_| ());
    run.map_err(|error| error.to_string())
}

/// Without an index, every access that ends inside the buffer is in range under checks 1 to 3
/// of a raw buffer, and under checks 1 to 3 of a buffer with a stride too (check 0 keeps an
/// access inside its first record, and drops every access to a raw one).
#[test]
fn each_range_check_against_each_stride() {
    for stride in [0, 1, 4, 16] {
        for check in 0..=3 {
            let count = records(stride, check, BUFFER_BYTES);
            let taken = answer(false, (stride, check, count));
            let want = check != 0 || (stride != 0 && STORED_BYTES <= stride);
            assert_eq!(
                taken.is_ok(),
                want,
                "stride {stride}, check {check}: {taken:?}"
            );
        }
    }
}

/// A buffer too small for the stores is refused under every check and stride that has no
/// rule to keep them out: the bytes are counted (check 3) or stride x records.
#[test]
fn a_buffer_the_stores_may_pass_is_refused() {
    for stride in [0, 1, 4] {
        for check in 1..=3 {
            let small = records(stride, check, STORED_BYTES - 4);
            let taken = answer(false, (stride, check, small));
            let error = taken.expect_err("past the buffer");
            assert!(
                error.contains("out of range"),
                "stride {stride}, check {check}: {error}"
            );
        }
    }
}

/// With a stride, checks 2 and 3 limit no index: an `idxen` access is refused there, and
/// accepted under checks 0 and 1 where the index is below the record count.
#[test]
fn an_index_is_taken_only_where_the_check_limits_it() {
    for check in [2, 3] {
        let error = answer(true, (4, check, records(4, check, BUFFER_BYTES))).expect_err("refused");
        assert!(error.contains("limits no index"), "check {check}: {error}");
    }
    for check in [0, 1] {
        let taken = answer(true, (4, check, records(4, check, BUFFER_BYTES)));
        assert!(taken.is_ok(), "check {check}: {taken:?}");
    }
}
