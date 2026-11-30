#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, RegistryError, Value};
use support::{fixture_memory, fixture_registry, query, vec_memory};

const POSIX: &str = "libScePosix";
const EBUSY: u64 = 16;
const EINVAL: u64 = 22;

/// The pthread names return the errno where the `sce` names return `0x80020000 | errno`.
#[test]
fn pthread_calls_return_the_errno() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    let posix = |nid, args| query(&registry, POSIX, nid, args, &memory);
    // A statically initialized mutex (handle 0) at 0x1000.
    assert_eq!(posix("7H0iTOciTLo", vec![0x1000]), 0);
    assert_eq!(posix("K-jXhbt2gn4", vec![0x1000]), EBUSY);
    assert_eq!(
        query(&registry, "libkernel", "upoVrzMHFeE", vec![0x1000], &memory),
        0x8002_0010
    );
    assert_eq!(posix("2Z+PpY6CaJg", vec![0x1000]), 0);
    assert_eq!(posix("dQHWEsJtoE4", vec![0]), EINVAL);
    assert_eq!(posix("dQHWEsJtoE4", vec![0x1010]), 0);
    assert_eq!(posix("HF7lK46xzjY", vec![0x1010]), 0);
    assert_eq!(posix("EotR8a3ASf4", vec![]), 1);
}

/// Guest memory at 0x1000 with a thread pointer, for the calls that set errno.
struct ThreadArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for ThreadArgs {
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

    /// The thread pointer is 0x1000, so errno is at 0x1030.
    fn thread_pointer(&self) -> Option<u64> {
        Some(0x1000)
    }
}

fn clock_gettime(registry: &os::Registry, memory: &Arc<Mutex<Vec<u8>>>, id: u64) -> u64 {
    let args = ThreadArgs {
        integers: vec![id, 0x1040],
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: POSIX,
        nid: "lLMT9vJAck0",
        caller: 0x4000,
        args: &args,
    };
    let Value::Integer(value) = registry.call(call).expect("clock_gettime") else {
        unreachable!("clock_gettime returns an integer");
    };
    value
}

/// `clock_gettime` returns 0 with the time, or -1 with errno set at the thread's errno slot.
#[test]
fn clock_gettime_returns_minus_one_and_sets_errno() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x60);
    assert_eq!(clock_gettime(&registry, &memory, 0), 0);
    let seconds = u64::from_le_bytes(memory.lock().expect("m")[0x40..0x48].try_into().expect("s"));
    assert!(seconds > 1_700_000_000);
    assert_eq!(clock_gettime(&registry, &memory, 99), u64::MAX);
    let errno = u32::from_le_bytes(memory.lock().expect("m")[0x30..0x34].try_into().expect("e"));
    assert_eq!(u64::from(errno), EINVAL);
}
