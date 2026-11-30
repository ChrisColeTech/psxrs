#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const INVALID: u64 = 0x8002_0016;
const INIT: &str = "m5-2bsNfv7s";
const DESTROY: &str = "waPcxYiR3WA";
const SETCLOCK: &str = "c-bxj027czs";

fn handle(memory: &std::sync::Mutex<Vec<u8>>) -> u64 {
    let memory = memory.lock().expect("memory");
    u64::from_le_bytes(memory[0..8].try_into().expect("handle"))
}

#[test]
fn init_writes_a_handle_that_setclock_and_destroy_accept() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    assert_eq!(
        query(&registry, "libkernel", INIT, vec![0x1000], &memory),
        0
    );
    assert_ne!(handle(&memory), 0);
    for clock in [0, 1, 2, 4] {
        assert_eq!(
            query(
                &registry,
                "libkernel",
                SETCLOCK,
                vec![0x1000, clock],
                &memory
            ),
            0
        );
    }
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        0
    );
    assert_eq!(handle(&memory), 0);
}

#[test]
fn null_pointers_unknown_clocks_and_stale_handles_are_invalid() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    assert_eq!(
        query(&registry, "libkernel", INIT, vec![0], &memory),
        INVALID
    );
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0], &memory),
        INVALID
    );
    // A zero handle (destroyed or never initialized) is refused.
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        INVALID
    );
    assert_eq!(
        query(&registry, "libkernel", INIT, vec![0x1000], &memory),
        0
    );
    assert_eq!(
        query(&registry, "libkernel", SETCLOCK, vec![0x1000, 3], &memory),
        INVALID
    );
    let stale = handle(&memory);
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        0
    );
    memory.lock().expect("memory")[0..8].copy_from_slice(&stale.to_le_bytes());
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        INVALID
    );
    assert_eq!(
        query(&registry, "libkernel", SETCLOCK, vec![0x1000, 0], &memory),
        INVALID
    );
}
