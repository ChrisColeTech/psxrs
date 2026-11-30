#![allow(clippy::expect_used)]

mod support;

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

const MMAP: &str = "BPE9s9vQQXo";
const ANON: u64 = 0x1000;
const FIXED: u64 = 0x10;
const NO_FD: u64 = 0xffff_ffff;

#[test]
fn anonymous_mappings_return_the_backend_address() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    let mapped = query(
        &registry,
        "libkernel",
        MMAP,
        vec![0, 100, 3, ANON, NO_FD, 0],
        &memory,
    );
    // The fixture's first free 16 KiB page past its 0x10 bytes at 0x1000.
    assert_eq!(mapped, 0x4000);
    let fixed = vec![0x4000_0000, 0x4000, 3, ANON | FIXED, NO_FD, 0];
    assert_eq!(
        query(&registry, "libkernel", MMAP, fixed, &memory),
        0x4000_0000
    );
}

#[test]
fn zero_length_and_misaligned_fixed_addresses_fail_with_minus_one() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x10);
    for args in [
        vec![0, 0, 3, ANON, NO_FD, 0],
        vec![0x4000_0100, 0x4000, 3, ANON | FIXED, NO_FD, 0],
    ] {
        assert_eq!(query(&registry, "libkernel", MMAP, args, &memory), u64::MAX);
    }
}

#[test]
fn msync_reports_whether_the_range_is_mapped() {
    let registry = fixture_registry();
    // The fixture maps 0x1000..0x9000; ranges are rounded out to 16 KiB pages first.
    let memory = fixture_memory(0x8000);
    let msync = |args: Vec<u64>| query(&registry, "libkernel", "tZY4+SZNFhA", args, &memory);
    assert_eq!(msync(vec![0x4000, 0x10, 1]), 0);
    assert_eq!(msync(vec![0x4123, 0x100, 0]), 0);
    assert_eq!(msync(vec![0x4123, 0x4000, 0]), u64::MAX);
    assert_eq!(msync(vec![0x10_0000, 0x10, 1]), u64::MAX);
    assert_eq!(msync(vec![0x4000, 0x10, 3]), u64::MAX);
}

#[test]
fn file_backed_mappings_fail_by_name() {
    let registry = fixture_registry();
    let args = QueryArgs {
        integers: vec![0, 0x4000, 1, 0, 3, 0],
        memory: fixture_memory(0x10),
    };
    let error = registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: "libkernel",
            nid: MMAP,
            caller: 0x4000,
            args: &args,
        })
        .expect_err("file-backed mmap is refused");
    assert!(
        error
            .to_string()
            .contains("file-backed mapping of descriptor 3"),
        "{error}"
    );
}
