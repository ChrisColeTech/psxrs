#![allow(clippy::expect_used)]

//! libSceIme's keyboard: the open's checks in order, one open at a time, and `sceImeUpdate`
//! handing the open's event to the handler the keyboard was opened with, once.

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, RegistryError, Value};
use support::{fixture_memory, fixture_registry, vec_memory};

const LIBRARY: &str = "libSceIme";
const OPEN: &str = "eaFXjfJv3xs";
const CLOSE: &str = "PMVehSlfZ94";
const UPDATE: &str = "-4GCfYdNF1s";
const PARAM: u64 = 0x1000;
const HANDLER: u64 = 0x7000;
const ARGUMENT: u64 = 0xabcd;

/// A handler call: the entry, the argument and the event's first twelve bytes.
type Handled = (u64, u64, [u8; 12]);

/// Arguments whose guest calls are recorded.
struct Recorded {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
    calls: Arc<Mutex<Vec<Handled>>>,
}

impl Args for Recorded {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.memory, address, out)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.memory, address, input)
    }

    fn map_memory(&self, hint: u64, size: u64, _: u32, _: u64, _: u64, align: u64) -> MapResult {
        vec_memory::map(&self.memory, hint, size, align)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let GuestCall::Function { entry, arguments } = call else {
            return Err(RegistryError::new("test", "guest call", "not a function"));
        };
        let mut event = [0u8; 12];
        self.read_memory(arguments[1], &mut event)?;
        let calls = &self.calls;
        calls
            .lock()
            .expect("calls")
            .push((entry, arguments[0], event));
        Ok(GuestCallResult {
            thread: 1,
            value: 0,
        })
    }
}

type MapResult = Result<u64, RegistryError>;

#[test]
fn the_keyboard_opens_once_and_its_event_reaches_its_handler() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x100);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let call = |nid: &str, integers: Vec<u64>| {
        let args = Recorded {
            integers,
            memory: Arc::clone(&memory),
            calls: Arc::clone(&calls),
        };
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module: LIBRARY,
            nid,
            caller: 0x4000,
            args: &args,
        };
        match registry.call(call).expect("ime call") {
            Value::Integer(value) => value,
            Value::Float(_) => panic!("a float"),
        }
    };
    let set = |at: usize, value: u64| {
        memory.lock().expect("memory")[at..at + 8].copy_from_slice(&value.to_le_bytes());
    };
    assert_eq!(call(UPDATE, vec![HANDLER]), 0x80bc_0002, "nothing open");
    assert_eq!(call(OPEN, vec![1, 0]), 0x80bc_0031, "no param");
    assert_eq!(call(OPEN, vec![1, PARAM]), 0x80bc_0022, "no handler");
    set(16, HANDLER);
    set(8, ARGUMENT);
    assert_eq!(call(OPEN, vec![u64::from(u32::MAX), PARAM]), 0x80bc_0010);
    set(0, 0x40);
    assert_eq!(call(OPEN, vec![1, PARAM]), 0x80bc_0015, "an unknown option");
    set(0, 0x3f | 1 << 32);
    assert_eq!(call(OPEN, vec![1, PARAM]), 0x80bc_0032, "reserved bytes");
    set(0, 0x3f);
    assert_eq!(call(OPEN, vec![1, PARAM]), 0);
    assert_eq!(call(OPEN, vec![1, PARAM]), 0x80bc_0001, "busy");
    assert_eq!(call(UPDATE, vec![0x9000]), 0x80bc_0002, "another handler");
    assert_eq!(call(UPDATE, vec![HANDLER]), 0);
    assert_eq!(call(UPDATE, vec![HANDLER]), 0);
    let calls = calls.lock().expect("calls").clone();
    let mut event = [0u8; 12];
    event[..4].copy_from_slice(&256u32.to_le_bytes());
    event[8..].copy_from_slice(&1u32.to_le_bytes());
    assert_eq!(
        calls,
        vec![(HANDLER, ARGUMENT, event)],
        "the open event, once"
    );
    assert_eq!(call(CLOSE, vec![1]), 0);
    assert_eq!(call(CLOSE, vec![1]), 0x80bc_0002);
    assert_eq!(call(OPEN, vec![1, PARAM]), 0, "open again after a close");
}
