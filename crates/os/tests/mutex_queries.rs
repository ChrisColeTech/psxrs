#![allow(clippy::expect_used)]

mod support;

use support::{fixture_memory, fixture_registry, query};

const INVALID: u64 = 0x8002_0016;
const NOT_PERMITTED: u64 = 0x8002_0001;
const BUSY: u64 = 0x8002_0010;
const DEADLOCK: u64 = 0x8002_000b;
const LOCK: &str = "9UK1vLZQft4";
const TRYLOCK: &str = "upoVrzMHFeE";
const UNLOCK: &str = "tn3VlD0hG60";
const DESTROY: &str = "2Of0f+3mhhE";
const INIT: &str = "cmo1RIYva9o";

fn handle(memory: &std::sync::Mutex<Vec<u8>>) -> u64 {
    let memory = memory.lock().expect("memory");
    u64::from_le_bytes(memory[0..8].try_into().expect("handle"))
}

fn set_handle(memory: &std::sync::Mutex<Vec<u8>>, value: u64) {
    memory.lock().expect("memory")[0..8].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn a_static_initializer_becomes_a_mutex_on_first_lock() {
    for initializer in [0u64, 1] {
        let registry = fixture_registry();
        let memory = fixture_memory(0x100);
        set_handle(&memory, initializer);
        assert_eq!(
            query(&registry, "libkernel", LOCK, vec![0x1000], &memory),
            0
        );
        let created = handle(&memory);
        assert!(created > 2, "initializer {initializer} was not replaced");
        assert_eq!(
            query(&registry, "libkernel", UNLOCK, vec![0x1000], &memory),
            0
        );
        assert_eq!(
            query(&registry, "libkernel", TRYLOCK, vec![0x1000], &memory),
            0
        );
        assert_eq!(handle(&memory), created);
        assert_eq!(
            query(&registry, "libkernel", UNLOCK, vec![0x1000], &memory),
            0
        );
    }
}

#[test]
fn unlocking_an_unused_static_mutex_is_not_permitted() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    assert_eq!(
        query(&registry, "libkernel", UNLOCK, vec![0x1000], &memory),
        NOT_PERMITTED
    );
    set_handle(&memory, 2);
    assert_eq!(
        query(&registry, "libkernel", UNLOCK, vec![0x1000], &memory),
        INVALID
    );
    assert_eq!(
        query(&registry, "libkernel", LOCK, vec![0x1000], &memory),
        INVALID
    );
}

#[test]
fn error_checking_relock_reports_deadlock_and_trylock_busy() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    assert_eq!(
        query(&registry, "libkernel", LOCK, vec![0x1000], &memory),
        0
    );
    assert_eq!(
        query(&registry, "libkernel", LOCK, vec![0x1000], &memory),
        DEADLOCK
    );
    assert_eq!(
        query(&registry, "libkernel", TRYLOCK, vec![0x1000], &memory),
        BUSY
    );
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        BUSY
    );
    assert_eq!(
        query(&registry, "libkernel", UNLOCK, vec![0x1000], &memory),
        0
    );
}

#[test]
fn destroy_marks_the_handle_and_accepts_unused_static_mutexes() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        0
    );
    assert_eq!(
        query(&registry, "libkernel", INIT, vec![0x1000, 0], &memory),
        0
    );
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        0
    );
    assert_eq!(handle(&memory), 2);
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0x1000], &memory),
        INVALID
    );
    assert_eq!(
        query(&registry, "libkernel", DESTROY, vec![0], &memory),
        INVALID
    );
}

fn flags(memory: &std::sync::Mutex<Vec<u8>>, object: u64) -> u32 {
    let at = (object - 0x1000 + 0x20) as usize;
    let memory = memory.lock().expect("memory");
    u32::from_le_bytes(memory[at..at + 4].try_into().expect("m_flags"))
}

/// The handle names a guest-memory object laid out as the console's `pthread_mutex`, the type in
/// `m_flags` at +0x20, which the guest itself updates (libc sets `PMUTEX_FLAG_PRIVATE` there); a
/// destroyed object's slot comes back zeroed for the next mutex.
#[test]
fn a_mutex_handle_names_guest_memory_with_its_type_in_m_flags() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let call = |nid, args| query(&registry, "libkernel", nid, args, &memory);
    assert_eq!(call(INIT, vec![0x1000, 0]), 0);
    let object = handle(&memory);
    assert!(
        object >= 0x1100,
        "object {object:#x} is not past the fixture"
    );
    assert_eq!(flags(&memory, object), 1);
    let at = (object - 0x1000 + 0x20) as usize;
    memory.lock().expect("memory")[at..at + 4].copy_from_slice(&0x101u32.to_le_bytes());
    assert_eq!(call(LOCK, vec![0x1000]), 0);
    assert_eq!(call(UNLOCK, vec![0x1000]), 0);
    assert_eq!(call(DESTROY, vec![0x1000]), 0);
    assert_eq!(call(INIT, vec![0x1000, 0]), 0);
    assert_eq!(handle(&memory), object);
    assert_eq!(flags(&memory, object), 1);
    set_handle(&memory, 1);
    assert_eq!(call(LOCK, vec![0x1000]), 0);
    let adaptive = handle(&memory);
    assert_eq!(adaptive, object + 0x80);
    assert_eq!(flags(&memory, adaptive), 4);
}
