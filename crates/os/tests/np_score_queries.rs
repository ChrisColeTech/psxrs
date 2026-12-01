#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const USER: u64 = 0x1000_0000;

/// A signed-out user gets no score title context, so no id names a context or a request.
#[test]
fn score_contexts_need_an_account() {
    const SCORE: &str = "libSceNpScore";
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, SCORE, nid, integers, &memory);
    assert_eq!(call("GWnWQNXZH5M", vec![0, USER]), 0x8055_0006);
    for nid in ["G0pE+RNCwfk", "gW8qyjYrUbk", "dK8-SgYf6r4", "1i7kmKbX6hk"] {
        assert_eq!(call(nid, vec![1]), 0x8055_070e, "{nid}");
    }
    assert_eq!(call("m1DfNRstkSQ", vec![1, 0x1000]), 0x8055_070e);
}

/// A Web API library context is an object: ids from 1 in rotation, and an ended one is gone.
#[test]
fn web_api_library_contexts_are_kept() {
    const WEB_API: &str = "libSceNpWebApi";
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, WEB_API, nid, integers, &memory);
    let init = || call("G3AnLNdRBjE", vec![0x1_0000, 0x8000]);
    let term = |id: u64| call("asz3TtIqGF8", vec![id]);
    assert_eq!(term(1), 0x8055_2904);
    assert_eq!(init(), 1);
    assert_eq!(init(), 2);
    assert_eq!(term(1), 0);
    assert_eq!(term(1), 0x8055_2904);
    // The ended id is not the next one made.
    assert_eq!(init(), 3);
    for id in 4..=0x7fff {
        assert_eq!(init(), id);
    }
    assert_eq!(init(), 1);
    assert_eq!(init(), 0x8055_291a);
}

/// A guest function's entry and its four arguments.
type GuestFunction = (u64, [u64; 4]);

/// Guest memory at 0x1000 and a record of every guest function the library calls.
struct Title {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
    called: Arc<Mutex<Vec<GuestFunction>>>,
}

impl Args for Title {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.memory, address, input)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        match call {
            GuestCall::Function { entry, arguments } => {
                self.called.lock().expect("calls").push((entry, arguments));
                Ok(GuestCallResult::default())
            }
            _ => Err(RegistryError::new("test", "guest call", "invalid")),
        }
    }
}

fn np(registry: &Registry, title: &mut Title, nid: &str, integers: &[u64]) -> u64 {
    title.integers = integers.to_vec();
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: "libSceNpManager",
        nid,
        caller: 0x4000,
        args: &*title,
    };
    match registry.call(call).expect("np call") {
        Value::Integer(value) => value,
        Value::Float(_) => unreachable!("integer results"),
    }
}

/// A state callback is told once that the user is signed out, as `(user, 1, argument)`;
/// ids run from 1 to 8, a function registers once, and the presence callback is never
/// called.
#[test]
fn state_callbacks_hear_signed_out_once() {
    const REGISTER: &str = "qQJfO8HAiaY";
    const UNREGISTER: &str = "M3wFXbYQtAA";
    const CHECK: &str = "3Zl8BePTh9Y";
    const INVALID_ID: u64 = 0x8055_0015;
    let registry = fixture_registry();
    let mut title = Title {
        integers: Vec::new(),
        memory: fixture_memory(16),
        called: Arc::default(),
    };
    let calls = Arc::clone(&title.called);
    let taken = || std::mem::take(&mut *calls.lock().expect("calls"));
    let mut np = |nid: &str, integers: &[u64]| np(&registry, &mut title, nid, integers);

    assert_eq!(np(CHECK, &[]), 0);
    assert!(taken().is_empty());
    assert_eq!(np(REGISTER, &[0, 7]), 0x8055_0003);
    assert_eq!(np(REGISTER, &[0x5000, 7]), 1);
    assert_eq!(np(REGISTER, &[0x5000, 9]), 0x8055_0008);
    assert_eq!(np(REGISTER, &[0x6000, 8]), 2);
    assert_eq!(np("KswxLxk4c1Y", &[0x7000, 1]), 0);
    assert_eq!(np(UNREGISTER, &[2]), 0);
    assert_eq!(np(UNREGISTER, &[2]), 0x8055_0009);
    assert_eq!(np(UNREGISTER, &[0]), INVALID_ID);
    assert_eq!(np(UNREGISTER, &[9]), INVALID_ID);
    assert_eq!(np(CHECK, &[]), 0);
    assert_eq!(taken(), vec![(0x5000, [USER, 1, 7, 0])]);
    assert_eq!(np(CHECK, &[]), 0);
    assert!(taken().is_empty());
    for argument in 2..=8 {
        assert_eq!(np(REGISTER, &[0x6000 + argument, argument]), argument);
    }
    assert_eq!(np(REGISTER, &[0x8000, 0]), 0x8055_001d);
    assert_eq!(np(CHECK, &[]), 0);
    let told = taken();
    assert_eq!(told.len(), 7);
    assert_eq!(told[6], (0x6008, [USER, 1, 8, 0]));
    assert_eq!(np("aJZyCcHxzu4", &[0]), 0);
}
