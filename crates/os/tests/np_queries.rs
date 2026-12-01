#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const NP: &str = "libSceNpManager";
const CREATE_ASYNC: &str = "eiqMCt9UshI";
const DELETE: &str = "S7QTn72PrDw";
const ABORT: &str = "OzKvTvg3ZYU";
const POLL: &str = "uqcPJLWL08M";
const WAIT: &str = "jyi5p9XWUSs";
const AVAILABILITY: &str = "8Z2Jc5GvGDI";
const PLUS: &str = "r6MyYJkryz8";
const PARENTAL: &str = "m9L3O6yst-U";
const USER: u64 = 0x1000_0000;
const INVALID_ARGUMENT: u64 = 0x8055_0003;
const SIGNED_OUT: u64 = 0x8055_0006;
const NOT_FOUND: u64 = 0x8055_0014;
const INVALID_ID: u64 = 0x8055_0015;

type Memory = Arc<Mutex<Vec<u8>>>;

fn word(memory: &Memory, offset: usize) -> u32 {
    let memory = memory.lock().expect("memory");
    u32::from_le_bytes(memory[offset..offset + 4].try_into().expect("four bytes"))
}

fn put(memory: &Memory, offset: usize, value: u64) {
    memory.lock().expect("memory")[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

/// A request is an object: ids from 0x20000001, the lowest free one first, thirty-two at
/// most; one that was never used has no result, and a deleted one is gone.
#[test]
fn requests_are_objects_with_ids_and_a_limit() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, NP, nid, integers, &memory);
    put(&memory, 0, 24);
    put(&memory, 0x20, 16);

    assert_eq!(call(CREATE_ASYNC, vec![0]), INVALID_ARGUMENT);
    assert_eq!(call(CREATE_ASYNC, vec![0x1020]), 0x8055_0011);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0001);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0002);
    assert_eq!(call(POLL, vec![0x2000_0001, 0]), INVALID_ARGUMENT);
    assert_eq!(call(POLL, vec![0x2000_0001, 0x1040]), INVALID_ID);
    assert_eq!(call(POLL, vec![0x2000_0003, 0x1040]), NOT_FOUND);
    assert_eq!(call(POLL, vec![0x2000_0000, 0x1040]), NOT_FOUND);
    assert_eq!(call(DELETE, vec![0x2000_0001]), 0);
    assert_eq!(call(DELETE, vec![0x2000_0001]), NOT_FOUND);
    assert_eq!(call(ABORT, vec![0x2000_0001]), NOT_FOUND);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0001);
    for id in 3..=32 {
        assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0000 + id);
    }
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x8055_0013);
    assert_eq!(call(DELETE, vec![0x2000_0020]), 0);
    assert_eq!(call(CREATE_ASYNC, vec![0x1000]), 0x2000_0020);
}

/// Each question to the network uses up its request and completes as signed out: the call
/// answers 0 for an asynchronous request and the poll (or wait) hands the code over; a
/// second use is refused, an aborted request says so, and arguments are checked first.
#[test]
fn a_signed_out_user_gets_signed_out_through_the_poll() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let call = |nid: &str, integers: Vec<u64>| query(&registry, NP, nid, integers, &memory);
    put(&memory, 0, 24);
    let request = || call(CREATE_ASYNC, vec![0x1000]);
    // The Plus parameter at 0x1040: its size, the user, and the feature asked about.
    put(&memory, 0x40, 56);
    put(&memory, 0x48, USER);
    put(&memory, 0x50, 1);
    memory.lock().expect("memory")[0x80..0x90].fill(0xee);

    let first = request();
    assert_eq!(call(AVAILABILITY, vec![first, USER]), 0);
    assert_eq!(call(POLL, vec![first, 0x1080]), 0);
    assert_eq!(u64::from(word(&memory, 0x80)), SIGNED_OUT);
    assert_eq!(word(&memory, 0x84), 0xeeee_eeee);
    assert_eq!(call(AVAILABILITY, vec![first, USER]), INVALID_ARGUMENT);
    assert_eq!(call(WAIT, vec![first, 0x1084]), 0);
    assert_eq!(u64::from(word(&memory, 0x84)), INVALID_ARGUMENT);
    assert_eq!(call(AVAILABILITY, vec![0x2000_0009, USER]), NOT_FOUND);

    let plus = request();
    assert_eq!(call(PLUS, vec![0, 0x1040, 0x1090]), INVALID_ARGUMENT);
    assert_eq!(call(PLUS, vec![plus, 0, 0x1090]), INVALID_ARGUMENT);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0]), INVALID_ARGUMENT);
    put(&memory, 0x50, 4);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0x1090]), INVALID_ARGUMENT);
    put(&memory, 0x40, 48);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0x1090]), 0x8055_0011);
    put(&memory, 0x40, 56);
    put(&memory, 0x50, 3);
    // None of the refusals used the request up.
    assert_eq!(call(POLL, vec![plus, 0x1080]), INVALID_ID);
    assert_eq!(call(PLUS, vec![plus, 0x1040, 0x1090]), 0);
    assert_eq!(call(POLL, vec![plus, 0x1080]), 0);
    assert_eq!(u64::from(word(&memory, 0x80)), SIGNED_OUT);
    assert_eq!(word(&memory, 0x90), 0, "the Plus result is not written");

    let parental = request();
    assert_eq!(
        call(PARENTAL, vec![parental, USER, 0, 0x10a0]),
        INVALID_ARGUMENT
    );
    assert_eq!(
        call(PARENTAL, vec![parental, USER, 0x1098, 0]),
        INVALID_ARGUMENT
    );
    assert_eq!(call(ABORT, vec![parental]), 0);
    assert_eq!(
        call(PARENTAL, vec![parental, USER, 0x1098, 0x10a0]),
        0x8055_0012
    );
    assert_eq!(call(POLL, vec![parental, 0x1080]), 0);
    assert_eq!(word(&memory, 0x80), 0x8055_0012);
    // Aborting a completed request changes nothing.
    assert_eq!(call(ABORT, vec![first]), 0);
    assert_eq!(call(POLL, vec![first, 0x1080]), 0);
    assert_eq!(u64::from(word(&memory, 0x80)), INVALID_ARGUMENT);
}

/// The account's ids are cleared and answered `SIGNED_OUT`.
#[test]
fn account_ids_are_cleared_and_signed_out() {
    let registry = fixture_registry();
    let memory = fixture_memory(128);
    memory.lock().expect("memory").fill(0xff);
    let call = |nid: &str, out: u64| query(&registry, NP, nid, vec![USER, out], &memory);
    assert_eq!(call("p-o74CnoNzY", 0), INVALID_ARGUMENT);
    assert_eq!(call("p-o74CnoNzY", 0x9000), 0x8002_000e);
    assert_eq!(call("p-o74CnoNzY", 0x1008), SIGNED_OUT);
    assert_eq!(call("rbknaUjpqWo", 0), INVALID_ARGUMENT);
    assert_eq!(call("rbknaUjpqWo", 0x1040), SIGNED_OUT);
    let memory = memory.lock().expect("memory");
    assert!(memory[0x08..0x2c].iter().all(|byte| *byte == 0));
    assert!(memory[0x40..0x48].iter().all(|byte| *byte == 0));
    assert_eq!(
        (memory[0x07], memory[0x2c], memory[0x48]),
        (0xff, 0xff, 0xff)
    );
}

/// Guest memory at 0x1000 and a record of every guest function the library calls.
struct Title {
    integers: Vec<u64>,
    memory: Memory,
    called: Arc<Mutex<Vec<(u64, [u64; 4])>>>,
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
        module: NP,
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
    let registry = fixture_registry();
    let mut title = Title {
        integers: Vec::new(),
        memory: fixture_memory(16),
        called: Arc::default(),
    };
    let calls = Arc::clone(&title.called);
    let taken = || std::mem::take(&mut *calls.lock().expect("calls"));

    assert_eq!(np(&registry, &mut title, CHECK, &[]), 0);
    assert!(taken().is_empty());
    assert_eq!(
        np(&registry, &mut title, REGISTER, &[0, 7]),
        INVALID_ARGUMENT
    );
    assert_eq!(np(&registry, &mut title, REGISTER, &[0x5000, 7]), 1);
    assert_eq!(
        np(&registry, &mut title, REGISTER, &[0x5000, 9]),
        0x8055_0008
    );
    assert_eq!(np(&registry, &mut title, REGISTER, &[0x6000, 8]), 2);
    assert_eq!(np(&registry, &mut title, "KswxLxk4c1Y", &[0x7000, 1]), 0);
    assert_eq!(np(&registry, &mut title, UNREGISTER, &[2]), 0);
    assert_eq!(np(&registry, &mut title, UNREGISTER, &[2]), 0x8055_0009);
    assert_eq!(np(&registry, &mut title, UNREGISTER, &[0]), INVALID_ID);
    assert_eq!(np(&registry, &mut title, UNREGISTER, &[9]), INVALID_ID);
    assert_eq!(np(&registry, &mut title, CHECK, &[]), 0);
    assert_eq!(taken(), vec![(0x5000, [USER, 1, 7, 0])]);
    assert_eq!(np(&registry, &mut title, CHECK, &[]), 0);
    assert!(taken().is_empty());
    for argument in 2..=8 {
        let function = 0x6000 + argument;
        assert_eq!(
            np(&registry, &mut title, REGISTER, &[function, argument]),
            argument
        );
    }
    assert_eq!(
        np(&registry, &mut title, REGISTER, &[0x8000, 0]),
        0x8055_001d
    );
    assert_eq!(np(&registry, &mut title, CHECK, &[]), 0);
    let told = taken();
    assert_eq!(told.len(), 7);
    assert_eq!(told[6], (0x6008, [USER, 1, 8, 0]));
    assert_eq!(np(&registry, &mut title, "aJZyCcHxzu4", &[0]), 0);
}
