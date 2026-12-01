#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const NET: &str = "libSceNet";
const CTL: &str = "libSceNetCtl";
const POOL_CREATE: &str = "dgJBaeJnGpo";
const POOL_DESTROY: &str = "K7RlrTkI-mw";
const POOL_STATS: &str = "rMyh97BU5pY";
const REGISTER: &str = "UJ+Z7Q+4ck0";
const UNREGISTER: &str = "Rqm2OnZMCz0";
const CHECK: &str = "iQw3iQPhvUQ";

type Memory = Arc<Mutex<Vec<u8>>>;
/// A guest function's entry and its four arguments.
type GuestFunction = (u64, [u64; 4]);

fn word(memory: &Memory, offset: usize) -> u32 {
    let memory = memory.lock().expect("memory");
    u32::from_le_bytes(memory[offset..offset + 4].try_into().expect("four bytes"))
}

/// A pool is an object with its own id and size: ids are reused only after a destroy, the
/// thirty-third pool is refused, and a destroyed or unknown id is a bad descriptor.
#[test]
fn pools_are_objects_with_ids_sizes_and_a_limit() {
    let registry = fixture_registry();
    let memory = fixture_memory(256);
    let pool = |size: u64| query(&registry, NET, POOL_CREATE, vec![0x1000, size, 0], &memory);
    let destroy = |id: u64| query(&registry, NET, POOL_DESTROY, vec![id], &memory);
    let stats = |id: u64, out: u64| query(&registry, NET, POOL_STATS, vec![id, out], &memory);

    assert_eq!(pool(0), 0x8041_0116);
    assert_eq!(pool(0x4000), 1);
    assert_eq!(pool(0x8000), 2);
    memory.lock().expect("memory")[0x20..0x38].fill(0xff);
    assert_eq!(stats(2, 0x1020), 0);
    let mut expected = [0u8; 24];
    expected[..8].copy_from_slice(&0x8000u64.to_le_bytes());
    assert_eq!(memory.lock().expect("memory")[0x20..0x38], expected);
    assert_eq!(stats(1, 0), 0x8041_0116);
    assert_eq!(stats(3, 0x1020), 0x8041_0109);
    assert_eq!(stats(1, 0x9000), 0x8041_010e);

    assert_eq!(destroy(1), 0);
    assert_eq!(destroy(1), 0x8041_0109);
    assert_eq!(destroy(0), 0x8041_0109);
    assert_eq!(destroy(33), 0x8041_0109);
    assert_eq!(stats(1, 0x1020), 0x8041_0109);
    assert_eq!(pool(0x1000), 1);
    for id in 3..=32 {
        assert_eq!(pool(0x1000), id);
    }
    assert_eq!(pool(0x1000), 0x8041_0117);
    assert_eq!(destroy(32), 0);
    assert_eq!(pool(0x2000), 32);
}

#[test]
fn htons_swaps_the_low_sixteen_bits() {
    let registry = fixture_registry();
    let memory = fixture_memory(16);
    let htons = |host: u64| query(&registry, NET, "iWQWrwiSt8A", vec![host], &memory);
    assert_eq!(htons(0x1234), 0x3412);
    assert_eq!(htons(0xffff_0000_0050), 0x5000);
}

/// No network is connected: the state is "disconnected" (0), and only the disconnected event
/// (1) has a result, which is no error.
#[test]
fn state_is_disconnected_and_only_that_event_has_a_result() {
    let registry = fixture_registry();
    let memory = fixture_memory(64);
    memory.lock().expect("memory").fill(0xff);
    let state = |out: u64| query(&registry, CTL, "uBPlr0lbuiI", vec![out], &memory);
    let result =
        |event: u64, out: u64| query(&registry, CTL, "0cBgduPRR+M", vec![event, out], &memory);
    assert_eq!(state(0x1010), 0);
    assert_eq!(word(&memory, 0x10), 0);
    assert_eq!(word(&memory, 0x14), 0xffff_ffff);
    assert_eq!(state(0), 0x8041_2107);
    assert_eq!(state(0x9000), 0x8041_2107);

    assert_eq!(result(1, 0x1020), 0);
    assert_eq!(word(&memory, 0x20), 0);
    assert_eq!(result(1, 0), 0x8041_2107);
    assert_eq!(result(0, 0x1024), 0x8041_210f);
    assert_eq!(result(3, 0x1024), 0x8041_210f);
    assert_eq!(word(&memory, 0x24), 0xffff_ffff);
}

/// Guest memory at 0x1000 and a record of every guest function the library calls.
struct Title {
    integers: Vec<u64>,
    memory: Memory,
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

fn ctl(registry: &Registry, title: &mut Title, nid: &str, integers: &[u64]) -> u64 {
    title.integers = integers.to_vec();
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module: CTL,
        nid,
        caller: 0x4000,
        args: &*title,
    };
    match registry.call(call).expect("net ctl call") {
        Value::Integer(value) => value,
        Value::Float(_) => unreachable!("integer results"),
    }
}

/// Each registered callback is called once, with the disconnected event and its own
/// argument; an unregistered one is never called; ids are checked and the table holds eight.
#[test]
fn callbacks_hear_of_the_disconnection_once() {
    let registry = fixture_registry();
    let mut title = Title {
        integers: Vec::new(),
        memory: fixture_memory(64),
        called: Arc::default(),
    };
    let calls = Arc::clone(&title.called);
    let memory = Arc::clone(&title.memory);
    let taken = || std::mem::take(&mut *calls.lock().expect("calls"));

    assert_eq!(ctl(&registry, &mut title, CHECK, &[]), 0);
    assert!(taken().is_empty());
    assert_eq!(
        ctl(&registry, &mut title, REGISTER, &[0, 7, 0x1000]),
        0x8041_2107
    );
    assert_eq!(
        ctl(&registry, &mut title, REGISTER, &[0x5000, 7, 0]),
        0x8041_2107
    );
    assert_eq!(
        ctl(&registry, &mut title, REGISTER, &[0x5000, 7, 0x9000]),
        0x8041_2107
    );
    memory.lock().expect("memory").fill(0xff);
    assert_eq!(
        ctl(&registry, &mut title, REGISTER, &[0x5000, 7, 0x1000]),
        0
    );
    assert_eq!(
        ctl(&registry, &mut title, REGISTER, &[0x6000, 8, 0x1004]),
        0
    );
    assert_eq!((word(&memory, 0), word(&memory, 4)), (0, 1));

    assert_eq!(ctl(&registry, &mut title, UNREGISTER, &[1]), 0);
    assert_eq!(ctl(&registry, &mut title, UNREGISTER, &[1]), 0x8041_2104);
    assert_eq!(ctl(&registry, &mut title, UNREGISTER, &[8]), 0x8041_2105);
    assert_eq!(ctl(&registry, &mut title, CHECK, &[]), 0);
    assert_eq!(taken(), vec![(0x5000, [1, 7, 0, 0])]);
    assert_eq!(ctl(&registry, &mut title, CHECK, &[]), 0);
    assert!(taken().is_empty());

    for id in 1..8 {
        assert_eq!(
            ctl(&registry, &mut title, REGISTER, &[0x7000, id, 0x1008]),
            0
        );
        assert_eq!(u64::from(word(&memory, 8)), id);
    }
    assert_eq!(
        ctl(&registry, &mut title, REGISTER, &[0x7000, 9, 0x1008]),
        0x8041_2103
    );
    assert_eq!(ctl(&registry, &mut title, CHECK, &[]), 0);
    let later: Vec<_> = (1..8).map(|id| (0x7000, [1, id, 0, 0])).collect();
    assert_eq!(taken(), later);
}
