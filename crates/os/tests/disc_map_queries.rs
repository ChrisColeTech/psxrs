#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const NO_BITMAP_INFO: u64 = 0x8110_0004;

/// An installed title has no disc-map bitmap: both range queries say so and write nothing.
#[test]
fn range_queries_answer_no_bitmap_info_and_write_nothing() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    memory.lock().expect("memory").fill(0xaa);
    let call = |nid, args| query(&registry, "libSceDiscMap", nid, args, &memory);
    assert_eq!(
        call("lbQKqsERhtE", vec![0x1000, 0, 0x100, 0x1020]),
        NO_BITMAP_INFO
    );
    let outputs = vec![0x1000, 0, 0x100, 0x1020, 0x1028, 0x1030];
    assert_eq!(call("ioKMruft1ek", outputs), NO_BITMAP_INFO);
    assert!(
        memory
            .lock()
            .expect("memory")
            .iter()
            .all(|byte| *byte == 0xaa)
    );
}

/// A device title's range is on the installed HDD: `fJgP+wqifno` zeroes its three output dwords
/// and succeeds. A null output is skipped (the reference skips it), so it need not be mapped.
#[test]
fn the_location_query_zeroes_its_outputs_and_succeeds() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    memory.lock().expect("memory").fill(0xaa);
    let call = |args| query(&registry, "libSceDiscMap", "fJgP+wqifno", args, &memory);
    assert_eq!(call(vec![0x1000, 0, 0x100, 0x1020, 0x1024, 0]), 0);
    let bytes = memory.lock().expect("memory");
    assert_eq!(&bytes[0x20..0x24], &[0, 0, 0, 0]);
    assert_eq!(&bytes[0x24..0x28], &[0, 0, 0, 0]);
    // The null second output was skipped, so the untouched byte at 0x28 is unchanged.
    assert_eq!(bytes[0x28], 0xaa);
}
