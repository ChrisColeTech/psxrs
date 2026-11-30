#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const INVALID: u64 = 0x8002_0016;
const AGAIN: u64 = 0x8002_0023;
const ALLOCATE: &str = "rTXw65xmLIA";
const PAGE: u64 = 0x4000;
/// The fixture registry's direct-memory size.
const SIZE: u64 = 0x1_2000_0000;
const OUT: u64 = 0x1000;

fn u64_at(memory: &std::sync::Mutex<Vec<u8>>, at: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("memory")[at..at + 8]
            .try_into()
            .expect("u64"),
    )
}

/// Alignment 0 means 16 KiB, so the whole range with no alignment allocates (Estival's
/// `(0, size, 0x6c000, 0, ...)`), and the next allocation starts where it ends.
#[test]
fn zero_alignment_is_one_page() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let call = |args| query(&registry, "libkernel", ALLOCATE, args, &memory);
    assert_eq!(call(vec![0, SIZE, 0x6c000, 0, 0, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), 0);
    assert_eq!(call(vec![0, SIZE, PAGE, 0, 3, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), 0x6c000);
}

/// A search end past the direct-memory size is clamped to it, not refused.
#[test]
fn search_end_is_clamped_to_the_size() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let call = |args| query(&registry, "libkernel", ALLOCATE, args, &memory);
    assert_eq!(call(vec![0, 0x7f_ffff_ffff, PAGE, PAGE, 0, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), 0);
    assert_eq!(call(vec![SIZE - PAGE, u64::MAX >> 1, PAGE, 0, 0, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), SIZE - PAGE);
    assert_eq!(
        call(vec![SIZE - PAGE, u64::MAX >> 1, PAGE, 0, 0, OUT]),
        AGAIN
    );
}

/// An alignment that is a multiple of 16 KiB but not a power of two rounds by remainder.
#[test]
fn alignment_rounds_by_remainder() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let call = |args| query(&registry, "libkernel", ALLOCATE, args, &memory);
    assert_eq!(call(vec![0, SIZE, PAGE, 0, 0, OUT]), 0);
    assert_eq!(call(vec![0, SIZE, PAGE, 3 * PAGE, 0, OUT]), 0);
    assert_eq!(u64_at(&memory, 0), 3 * PAGE);
}

/// Malformed arguments are EINVAL and write nothing; a range too small or full is EAGAIN.
#[test]
fn malformed_requests_are_refused() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    memory.lock().expect("memory")[..8].fill(0xaa);
    let call = |args| query(&registry, "libkernel", ALLOCATE, args, &memory);
    let negative = 1u64 << 63;
    assert_eq!(call(vec![negative, SIZE, PAGE, 0, 0, OUT]), INVALID);
    assert_eq!(call(vec![0, negative, PAGE, 0, 0, OUT]), INVALID);
    assert_eq!(call(vec![0, SIZE, 0, 0, 0, OUT]), INVALID);
    assert_eq!(call(vec![0, SIZE, 0x1000, 0, 0, OUT]), INVALID);
    assert_eq!(call(vec![0, SIZE, PAGE, 0x1000, 0, OUT]), INVALID);
    assert_eq!(call(vec![0, SIZE, PAGE, 0, 11, OUT]), INVALID);
    assert_eq!(call(vec![0, SIZE, PAGE, 0, 0, 0]), INVALID);
    assert_eq!(u64_at(&memory, 0), 0xaaaa_aaaa_aaaa_aaaa);
    assert_eq!(call(vec![PAGE, PAGE, PAGE, 0, 0, OUT]), AGAIN);
    assert_eq!(call(vec![0, PAGE, 2 * PAGE, 0, 0, OUT]), AGAIN);
    assert_eq!(call(vec![0, SIZE, SIZE + PAGE, 0, 0, OUT]), AGAIN);
    assert_eq!(u64_at(&memory, 0), 0xaaaa_aaaa_aaaa_aaaa);
}
