#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{Backend, Call};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

const SET_HEAP_API: &str = "p5EcQeEeJAE";
const TABLE: u64 = 0x1000;

fn table(entries: &[u64]) -> Arc<Mutex<Vec<u8>>> {
    let memory = fixture_memory(0x100);
    let mut bytes = memory.lock().expect("memory");
    for (index, entry) in entries.iter().enumerate() {
        bytes[index * 8..index * 8 + 8].copy_from_slice(&entry.to_le_bytes());
    }
    drop(bytes);
    memory
}

/// The refusal the call stops with.
fn refusal(registry: &os::Registry, address: u64, memory: &Arc<Mutex<Vec<u8>>>) -> String {
    let args = QueryArgs {
        integers: vec![address],
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libkernel",
        nid: SET_HEAP_API,
        caller: 0x4000,
        args: &args,
    };
    registry.call(call).expect_err("refused").to_string()
}

/// A table with malloc and free is accepted, and the same table may be set again.
#[test]
fn a_table_with_malloc_and_free_is_accepted_once_or_again() {
    let registry = fixture_registry();
    let memory = table(&[0x1_4201_fc20, 0x1_4201_fc40, 0x1_4201_fdd0]);
    let set = || query(&registry, "libkernel", SET_HEAP_API, vec![TABLE], &memory);
    assert_eq!(set(), 0);
    assert_eq!(set(), 0);
}

/// A different table cannot replace the active one.
#[test]
fn an_active_table_is_not_replaced() {
    let registry = fixture_registry();
    let first = table(&[0x1_4201_fc20, 0x1_4201_fc40]);
    let second = table(&[0x1_5000_0000, 0x1_5000_0010]);
    assert_eq!(
        query(&registry, "libkernel", SET_HEAP_API, vec![TABLE], &first),
        0
    );
    let error = refusal(&registry, TABLE, &second);
    assert!(error.contains("cannot be replaced"), "{error}");
}

/// A null table, or one missing malloc or free, is refused by name.
#[test]
fn malformed_tables_are_refused() {
    let registry = fixture_registry();
    let memory = table(&[0x1_4201_fc20, 0]);
    let error = refusal(&registry, 0, &memory);
    assert!(error.contains("null allocator table"), "{error}");
    let error = refusal(&registry, TABLE, &memory);
    assert!(error.contains("malloc and free are required"), "{error}");
}
