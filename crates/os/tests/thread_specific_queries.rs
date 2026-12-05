#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const KERNEL: &str = "libkernel";

/// Guest memory at 0x1000, running as guest thread `thread`.
struct OnThread {
    thread: u64,
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for OnThread {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.memory, address, output)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.memory, address, input)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        match call {
            GuestCall::Current => Ok(GuestCallResult {
                thread: self.thread,
                value: 0,
            }),
            _ => Err(RegistryError::new("test", "guest call", "invalid")),
        }
    }
}

fn on(registry: &Registry, memory: &Arc<Mutex<Vec<u8>>>, thread: u64, nid: &str, a: &[u64]) -> u64 {
    let args = OnThread {
        thread,
        integers: a.to_vec(),
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Lift,
        thread,
        module: KERNEL,
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call).expect("thread query") {
        Value::Integer(value) => value,
        Value::Float(_) => unreachable!("integer results"),
    }
}

fn read(memory: &Arc<Mutex<Vec<u8>>>, offset: usize, size: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes[..size].copy_from_slice(&memory.lock().expect("m")[offset..offset + size]);
    u64::from_le_bytes(bytes)
}

/// Keys are per thread, a deleted key's value is gone from its next life, the POSIX names return
/// the errno, and an unallocated key is EINVAL.
#[test]
fn thread_specific_values_are_per_thread_and_per_key_life() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    assert_eq!(on(&registry, &memory, 1, "geDaqgH9lTg", &[0x1000, 0]), 0);
    let key = read(&memory, 0, 4);
    assert_eq!(on(&registry, &memory, 1, "+BzXYkqYeLE", &[key, 0xabc]), 0);
    assert_eq!(on(&registry, &memory, 2, "eoht7mQOCmo", &[key]), 0);
    assert_eq!(on(&registry, &memory, 1, "eoht7mQOCmo", &[key]), 0xabc);
    assert_eq!(on(&registry, &memory, 1, "PrdHuuDekhY", &[key]), 0);
    assert_eq!(on(&registry, &memory, 1, "eoht7mQOCmo", &[key]), 0);
    assert_eq!(
        on(&registry, &memory, 1, "+BzXYkqYeLE", &[key, 1]),
        0x8002_0016
    );
    assert_eq!(on(&registry, &memory, 1, "WrOLvHU0yQM", &[key, 1]), 22);
    assert_eq!(on(&registry, &memory, 1, "mqULNdimTn0", &[0x1004, 0]), 0);
    assert_eq!(read(&memory, 4, 4), key);
    assert_eq!(on(&registry, &memory, 1, "eoht7mQOCmo", &[key]), 0);
    assert_eq!(
        on(&registry, &memory, 1, "PrdHuuDekhY", &[999]),
        0x8002_0016
    );
}

/// Attribute getters read back what the setters stored; a policy outside FIFO..RR is ENOTSUP and
/// a policy sets its default priority; a live thread's priority and mask read back, main's from
/// the defaults; a thread that is not running is ESRCH.
#[test]
fn scheduling_attributes_and_live_threads_read_back() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let call = |nid, args: Vec<u64>| query(&registry, KERNEL, nid, args, &memory);
    assert_eq!(call("nsYoNRywwNg", vec![0x1000]), 0);
    assert_eq!(call("JaRMy+QcpeU", vec![0x1000, 0x1010]), 0);
    assert_eq!(read(&memory, 0x10, 4), 0);
    assert_eq!(call("-fA+7ZlGDQs", vec![0x1000, 0x1010]), 0);
    assert_eq!(read(&memory, 0x10, 8), 1 << 20);
    assert_eq!(call("4+h9EzwKF4I", vec![0x1000, 7]), 0x8002_002d);
    assert_eq!(call("4+h9EzwKF4I", vec![0x1000, 2]), 0);
    assert_eq!(call("FXPWHNk8Of0", vec![0x1000, 0x1010]), 0);
    assert_eq!(read(&memory, 0x10, 4), 0x384);
    assert_eq!(call("3qxgM4ezETA", vec![0x1000, 0x3c]), 0);
    assert_eq!(call("El+cQ20DynU", vec![0x1000, 0x4000]), 0, "a guard size");
    assert_eq!(call("El+cQ20DynU", vec![0, 0x4000]), 0x8002_0016);
    assert_eq!(call("8+s5BzZjxSg", vec![0x1000, 0x1010]), 0);
    assert_eq!(read(&memory, 0x10, 8), 0x3c);
    assert_eq!(call("JaRMy+QcpeU", vec![0, 0x1010]), 0x8002_0016);
    // Live threads: the caller is thread 1 with no record (main).
    assert_eq!(call("1tKyG7RlMJo", vec![1, 0x1020]), 0);
    assert_eq!(read(&memory, 0x20, 4), 700);
    assert_eq!(call("W0Hpm2X0uPE", vec![1, 300]), 0);
    assert_eq!(call("1tKyG7RlMJo", vec![1, 0x1020]), 0);
    assert_eq!(read(&memory, 0x20, 4), 300);
    assert_eq!(call("bt3CTBKmGyI", vec![1, 0x0f]), 0);
    assert_eq!(call("rcrVFJsQWRY", vec![1, 0x1028]), 0);
    assert_eq!(read(&memory, 0x28, 8), 0x0f);
    assert_eq!(call("rcrVFJsQWRY", vec![42, 0x1028]), 0x8002_0003);
    assert_eq!(call("W0Hpm2X0uPE", vec![42, 300]), 0x8002_0003);
    assert_eq!(call("EI-5-jlq2dE", vec![]), 1);
    // The POSIX attribute names run the same work and return the errno.
    assert_eq!(
        query(
            &registry,
            "libScePosix",
            "2Q0z6rnBrTE",
            vec![0x1000, 1],
            &memory
        ),
        22
    );
    assert_eq!(
        query(
            &registry,
            "libScePosix",
            "zHchY8ft5pk",
            vec![0x1000],
            &memory
        ),
        0
    );
}

/// One `thread_specific_next` request of the finishing `thread`: the pair it wrote, if any.
fn next(registry: &Registry, memory: &Arc<Mutex<Vec<u8>>>, thread: u64) -> Option<(u64, u64)> {
    let args = OnThread {
        thread,
        integers: vec![0x1020],
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Lift,
        thread,
        module: os::RUNTIME_LIBRARY,
        nid: os::THREAD_SPECIFIC_NEXT,
        caller: 0,
        args: &args,
    };
    match registry.call(call).expect("next") {
        Value::Integer(0) => None,
        Value::Integer(1) => Some((read(memory, 0x20, 8), read(memory, 0x28, 8))),
        other => unreachable!("{other:?}"),
    }
}

/// A finishing thread is handed each of its keys' destructors once with the value, in key order,
/// the value cleared first; no call for a null value, a key without a destructor, a deleted key
/// or another thread's value. A value a destructor sets again is served by a later pass, four
/// passes at most; afterwards the thread has no values.
#[test]
fn a_finishing_thread_is_handed_its_key_destructors() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let key = |destructor: u64| {
        assert_eq!(
            on(&registry, &memory, 1, "geDaqgH9lTg", &[0x1000, destructor]),
            0
        );
        read(&memory, 0, 4)
    };
    let set = |thread, key, value| on(&registry, &memory, thread, "+BzXYkqYeLE", &[key, value]);
    let get = |thread, key| on(&registry, &memory, thread, "eoht7mQOCmo", &[key]);
    let (first, plain, second, deleted) = (key(0xd100), key(0), key(0xd200), key(0xd300));
    let null = key(0xd400);
    for (key, value) in [
        (second, 0x22),
        (first, 0x11),
        (plain, 0x33),
        (deleted, 0x44),
    ] {
        assert_eq!(set(2, key, value), 0);
    }
    assert_eq!(set(2, null, 0), 0);
    assert_eq!(set(3, first, 0x99), 0);
    assert_eq!(on(&registry, &memory, 1, "PrdHuuDekhY", &[deleted]), 0);
    assert_eq!(next(&registry, &memory, 2), Some((0xd100, 0x11)));
    assert_eq!(get(2, first), 0, "cleared before its destructor runs");
    // The first destructor sets its key again: served by the next pass, after the others.
    assert_eq!(set(2, first, 0x12), 0);
    assert_eq!(next(&registry, &memory, 2), Some((0xd200, 0x22)));
    assert_eq!(next(&registry, &memory, 2), Some((0xd100, 0x12)));
    assert_eq!(next(&registry, &memory, 2), None);
    assert_eq!(get(2, plain), 0);
    assert_eq!(get(3, first), 0x99, "another thread's value is untouched");
    // A destructor that always sets its value again is called in four passes, then dropped.
    for pass in 0..4 {
        assert_eq!(next(&registry, &memory, 3), Some((0xd100, 0x99 + pass)));
        assert_eq!(set(3, first, 0x9a + pass), 0);
    }
    assert_eq!(next(&registry, &memory, 3), None);
    assert_eq!(get(3, first), 0);
    assert_eq!(next(&registry, &memory, 3), None);
}
