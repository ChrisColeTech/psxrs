#![allow(clippy::expect_used)]

//! The POSIX thread names return the errno itself, `pthread_create` passes no name, and POSIX
//! semaphores count, block, wake and fail with -1 and the thread's errno.

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use os::{
    Args, Backend, Call, GuestCall, GuestCallResult, GuestThreadContext, Registry, RegistryError,
    Value,
};
use support::{fixture_memory, fixture_registry, vec_memory};

const POSIX: &str = "libScePosix";
const SEM: u64 = 0x1100;
const COND: u64 = 0x1200;
const THREAD: u64 = 0x1300;
const INVALID: u32 = 22;
const OVERFLOW: u32 = 84;
const INIT: &str = "pDuPEf3m4fI";
const WAIT: &str = "YCV5dGGBcCo";
const POST: &str = "IKP8typ0QUk";
const DESTROY: &str = "cDW233RAwWo";

/// Guest memory at 0x1000 with the thread pointer there too, so errno is at 0x1030.
struct ThreadArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
    spawned: Mutex<Vec<GuestThreadContext>>,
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

    /// A condition's object is a slot in mapped guest memory (F6).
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

    fn thread_pointer(&self) -> Option<u64> {
        Some(0x1000)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        if let GuestCall::Spawn(context) = call {
            self.spawned.lock().expect("spawned").push(context);
        }
        Ok(GuestCallResult {
            thread: 7,
            value: 0,
        })
    }
}

struct Title {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Title {
    fn new() -> Arc<Self> {
        let mut registry = fixture_registry();
        os::register_ps5(&mut registry, Vec::new()).expect("ps5");
        let memory = fixture_memory(0x800);
        Arc::new(Self { registry, memory })
    }

    fn run(&self, nid: &str, integers: Vec<u64>) -> (u64, Vec<GuestThreadContext>) {
        let args = ThreadArgs {
            integers,
            memory: Arc::clone(&self.memory),
            spawned: Mutex::default(),
        };
        let call = Call {
            backend: Backend::Native,
            thread: 1,
            module: POSIX,
            nid,
            caller: 0x4000,
            args: &args,
        };
        let value = match self.registry.call(call).expect("call") {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        };
        (value, args.spawned.into_inner().expect("spawned"))
    }

    fn call(&self, nid: &str, integers: Vec<u64>) -> u64 {
        self.run(nid, integers).0
    }

    fn word(&self, address: u64) -> u32 {
        let mut bytes = [0; 4];
        vec_memory::read(&self.memory, address, &mut bytes).expect("word");
        u32::from_le_bytes(bytes)
    }

    fn fails(&self, nid: &str, integers: Vec<u64>, errno: u32) {
        assert_eq!(self.call(nid, integers), u64::MAX, "{nid}");
        assert_eq!(self.word(0x1030), errno, "{nid}");
    }
}

#[test]
fn condition_names_return_the_errno_itself() {
    let title = Title::new();
    assert_eq!(title.call("0TyVk4MSLt0", vec![0, 0]), u64::from(INVALID));
    assert_eq!(title.call("0TyVk4MSLt0", vec![COND, 0]), 0);
    assert_eq!(title.call("2MOy+rUfuhQ", vec![COND]), 0);
    assert_eq!(title.call("RXXqi4CtF8w", vec![COND]), 0);
    assert_eq!(title.call("RXXqi4CtF8w", vec![COND]), u64::from(INVALID));
    assert_eq!(title.call("mKoTx03HRWA", vec![COND]), 0);
    assert_eq!(title.call("dJcuQVn6-Iw", vec![COND]), 0);
    assert_eq!(title.call("dJcuQVn6-Iw", vec![COND]), u64::from(INVALID));
    assert_eq!(title.call("+U1R4WtXvoc", vec![0]), u64::from(INVALID));
    assert_eq!(title.call("7Xl257M4VNI", vec![5, 5]), 1);
    assert_eq!(title.call("7Xl257M4VNI", vec![5, 6]), 0);
    assert_eq!(title.call("B5GmVDKwpn0", vec![]), 0);
}

/// The fifth register is not an argument of `pthread_create`: here it points nowhere.
#[test]
fn a_created_thread_has_no_name() {
    let title = Title::new();
    let leftover = 0x9000_0000;
    let (code, spawned) = title.run("OxhIB8LB-PQ", vec![THREAD, 0, 0x5000, 9, leftover]);
    assert_eq!(code, 0);
    assert_eq!(title.word(THREAD), 7);
    let [context] = spawned.as_slice() else {
        panic!("one thread: {}", spawned.len());
    };
    assert_eq!((context.entry, context.argument), (0x5000, 9));
    assert_eq!(context.name, "");
    assert_eq!(
        title.call("OxhIB8LB-PQ", vec![THREAD, 0, 0, 0, 0]),
        u64::from(INVALID)
    );
}

#[test]
fn a_semaphore_counts_and_mirrors_its_state() {
    let title = Title::new();
    title.fails(INIT, vec![0, 0, 1], INVALID);
    title.fails(INIT, vec![SEM, 0, 0x8000_0000], INVALID);
    title.fails(INIT, vec![0x9000_0000, 0, 1], INVALID);
    for nid in [WAIT, POST, DESTROY] {
        title.fails(nid, vec![SEM], INVALID);
    }
    assert_eq!(title.call(INIT, vec![SEM, 1, 2]), 0);
    let state = [0, 4, 8, 12].map(|offset| title.word(SEM + offset));
    assert_eq!(state, [0x09fa, 0, 2, 1]);
    assert_eq!(title.call(WAIT, vec![SEM]), 0);
    assert_eq!(title.word(SEM + 8), 1);
    assert_eq!(title.call(POST, vec![SEM]), 0);
    assert_eq!(title.word(SEM + 8), 2);
    assert_eq!(title.call(INIT, vec![SEM, 0, 0x7fff_ffff]), 0);
    title.fails(POST, vec![SEM], OVERFLOW);
    assert_eq!(title.call(DESTROY, vec![SEM]), 0);
    assert_eq!(title.word(SEM), 0);
    title.fails(DESTROY, vec![SEM], INVALID);
}

/// GTA VI sets its threads' policy and priority by their POSIX names. The fixture's calling
/// thread is 7.
#[test]
fn a_threads_schedule_is_set_and_read_back() {
    let (set, get, param, out) = ("Xs9hdiD7sAA", "FIs3-UQT9sg", 0x1400, 0x1410);
    let title = Title::new();
    vec_memory::write(&title.memory, param, &0x300_u32.to_le_bytes()).expect("param");
    assert_eq!(title.call(set, vec![7, 1, param]), 0);
    assert_eq!(title.call(get, vec![7, out, out + 4]), 0);
    assert_eq!([title.word(out), title.word(out + 4)], [1, 0x300]);
    assert_eq!(title.call(get, vec![7, 0, out + 4]), u64::from(INVALID));
    assert_eq!(title.call(set, vec![7, 1, 0]), u64::from(INVALID));
    // A thread that isn't running: ESRCH.
    assert_eq!(title.call(set, vec![99, 1, param]), 3);
    assert_eq!(title.call(get, vec![99, out, out + 4]), 3);
}

#[test]
fn a_post_releases_a_waiting_thread() {
    let title = Title::new();
    assert_eq!(title.call(INIT, vec![SEM, 0, 0]), 0);
    let waiting = Arc::clone(&title);
    let waiter = std::thread::spawn(move || waiting.call(WAIT, vec![SEM]));
    let limit = Instant::now() + Duration::from_secs(5);
    while title.word(SEM + 4) == 0 {
        assert!(Instant::now() < limit, "no waiter seen");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!waiter.is_finished());
    assert_eq!(title.call(POST, vec![SEM]), 0);
    assert_eq!(waiter.join().expect("waiter"), 0);
    assert_eq!([title.word(SEM + 4), title.word(SEM + 8)], [0, 0]);
}
