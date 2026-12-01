#![allow(clippy::expect_used)]

#[path = "support/vec_memory.rs"]
mod vec_memory;

use std::sync::{Arc, Mutex, mpsc};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

const MUTEX_INIT: &str = "cmo1RIYva9o";
const MUTEX_LOCK: &str = "9UK1vLZQft4";
const MUTEX_UNLOCK: &str = "tn3VlD0hG60";
const COND_INIT: &str = "2Tb92quprl0";
const COND_WAIT: &str = "WKAXJ4XBPQ4";
const COND_TIMEDWAIT: &str = "BmMjYxmew1w";
const COND_BROADCAST: &str = "JGgj7Uvrl+A";
const TIMED_OUT: u64 = 0x8002_003c;

struct ThreadArgs {
    thread: u64,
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

    fn map_memory(
        &self,
        hint: u64,
        size: u64,
        _protection: u32,
        _flags: u64,
        _physical: u64,
        alignment: u64,
    ) -> Result<u64, RegistryError> {
        vec_memory::map(&self.memory, hint, size, alignment)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        if call == GuestCall::Current {
            let thread = self.thread;
            return Ok(GuestCallResult { thread, value: 0 });
        }
        Err(RegistryError::new("test guest call", "operation", "none"))
    }
}

type Memory = Arc<Mutex<Vec<u8>>>;

fn call(registry: &Registry, memory: &Memory, thread: u64, nid: &str, integers: Vec<u64>) -> u64 {
    let args = ThreadArgs {
        thread,
        integers,
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Native,
        thread,
        module: "libkernel",
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call).expect("call") {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

/// A broadcast wakes the threads that are waiting when it is made. A thread that begins to
/// wait on the same condition afterwards is not woken by it and does not use up the wake of a
/// thread that was (Neptunia x SK: main posts a job, broadcasts, and waits on the job
/// threads' own condition for the result).
#[test]
fn a_late_waiter_does_not_take_an_earlier_waiters_wake() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let registry = Arc::new(registry);
    let memory: Memory = Arc::new(Mutex::new(vec![0; 32]));
    assert_eq!(call(&registry, &memory, 1, MUTEX_INIT, vec![0x1000, 0]), 0);
    assert_eq!(call(&registry, &memory, 1, COND_INIT, vec![0x1008, 0]), 0);
    let (ready, started) = mpsc::channel();
    let (woke, woken) = mpsc::channel();
    let (worker_registry, worker_memory) = (Arc::clone(&registry), Arc::clone(&memory));
    let worker = std::thread::spawn(move || {
        let call = |nid, integers| call(&worker_registry, &worker_memory, 2, nid, integers);
        assert_eq!(call(MUTEX_LOCK, vec![0x1000]), 0);
        ready.send(()).expect("ready");
        let waited = call(COND_WAIT, vec![0x1008, 0x1000]);
        assert_eq!(call(MUTEX_UNLOCK, vec![0x1000]), 0);
        woke.send(waited).expect("woke");
    });
    started.recv().expect("worker holds the mutex");
    // The worker's wait is what releases the mutex, so once this lock succeeds it is waiting.
    assert_eq!(call(&registry, &memory, 1, MUTEX_LOCK, vec![0x1000]), 0);
    assert_eq!(call(&registry, &memory, 1, COND_BROADCAST, vec![0x1008]), 0);
    let late = call(
        &registry,
        &memory,
        1,
        COND_TIMEDWAIT,
        vec![0x1008, 0x1000, 20_000],
    );
    assert_eq!(
        late, TIMED_OUT,
        "the broadcast was made before this wait began"
    );
    assert_eq!(call(&registry, &memory, 1, MUTEX_UNLOCK, vec![0x1000]), 0);
    assert_eq!(woken.recv().expect("the earlier waiter woke"), 0);
    worker.join().expect("worker");
}
