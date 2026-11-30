#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const TRACE_INFO: &str = "NWtTN10cJzE";

fn u64_at(memory: &std::sync::Mutex<Vec<u8>>, at: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("memory")[at..at + 8]
            .try_into()
            .expect("u64"),
    )
}

/// The info gets no segment callback and pointers to a zero mask and a zero 64-entry table in
/// one mapped page; a second call hands out the same page; the caller's size and flag stay.
#[test]
fn trace_info_points_at_a_zeroed_mask_and_table() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    memory.lock().expect("memory")[..0x20].fill(0xaa);
    let call = || {
        query(
            &registry,
            "libSceLibcInternalExt",
            TRACE_INFO,
            vec![0x1000],
            &memory,
        )
    };
    assert_eq!(call(), 0);
    let bytes = memory.lock().expect("memory")[..0x10].to_vec();
    assert_eq!(&bytes[..0x0c], &[0xaa; 0x0c]);
    assert_eq!(&bytes[0x0c..0x10], &[0; 4]);
    let mask = u64_at(&memory, 0x10);
    let table = u64_at(&memory, 0x18);
    assert_eq!(table, mask + 8);
    let start = (mask - 0x1000) as usize;
    let page = memory.lock().expect("memory")[start..start + 8 + 64 * 8].to_vec();
    assert!(page.iter().all(|byte| *byte == 0));
    assert_eq!(call(), 0);
    assert_eq!(u64_at(&memory, 0x10), mask);
    assert_eq!(
        query(
            &registry,
            "libSceLibcInternalExt",
            TRACE_INFO,
            vec![0],
            &memory
        ),
        0
    );
}
