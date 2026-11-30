#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const INVALID: u64 = 0x8002_0016;
const NO_SUCH_THREAD: u64 = 0x8002_0003;
const ATTR_INIT: &str = "nsYoNRywwNg";
const ATTR_GET: &str = "x1X76arYMxU";
const GET_AFFINITY: &str = "8+s5BzZjxSg";

fn mask(memory: &std::sync::Mutex<Vec<u8>>) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("memory")[0x10..0x18]
            .try_into()
            .expect("mask"),
    )
}

/// The calling (main) thread reports the default attributes: libc reads its CPU mask from them,
/// all ones while no affinity was set.
#[test]
fn the_calling_thread_reports_default_attributes_and_an_unset_affinity() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x20);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    assert_eq!(call(ATTR_INIT, vec![0x1000]), 0);
    assert_eq!(call(ATTR_GET, vec![1, 0x1000]), 0);
    assert_eq!(call(GET_AFFINITY, vec![0x1000, 0x1010]), 0);
    assert_eq!(mask(&memory), u64::MAX);
}

/// A thread that is neither recorded nor the caller is ESRCH; null or unknown objects are EINVAL.
#[test]
fn unknown_threads_and_objects_are_refused() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x20);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    assert_eq!(call(ATTR_INIT, vec![0x1000]), 0);
    assert_eq!(call(ATTR_GET, vec![0x99, 0x1000]), NO_SUCH_THREAD);
    assert_eq!(call(ATTR_GET, vec![0, 0x1000]), INVALID);
    assert_eq!(call(ATTR_GET, vec![1, 0]), INVALID);
    assert_eq!(call(ATTR_GET, vec![1, 0x1008]), INVALID);
    assert_eq!(call(GET_AFFINITY, vec![0x1008, 0x1010]), INVALID);
    assert_eq!(call(GET_AFFINITY, vec![0x1000, 0]), INVALID);
}
