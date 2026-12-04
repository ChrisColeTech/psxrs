//! Who is woken by whom. The probe counts untimed sleeps and wake-ups under the state lock, so a
//! thread that is counted asleep is asleep once this test holds that lock.

use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use super::*;
use crate::{Backend, Call, GuestCallResult};

#[path = "sync_cost.rs"]
mod cost;
#[path = "sync_destroy.rs"]
mod destroy;
#[path = "sync_image.rs"]
mod image;
#[path = "sync_probe.rs"]
mod probe;
#[path = "sync_stress.rs"]
mod stress;

pub(crate) use probe::Probe;

const MUTEX_INIT: &str = "cmo1RIYva9o";
const LOCK: &str = "9UK1vLZQft4";
const TRYLOCK: &str = "upoVrzMHFeE";
const TIMEDLOCK: &str = "IafI2PxcPnQ";
const UNLOCK: &str = "tn3VlD0hG60";
const DESTROY: &str = "2Of0f+3mhhE";
const COND_INIT: &str = "2Tb92quprl0";
const COND_WAIT: &str = "WKAXJ4XBPQ4";
const COND_TIMEDWAIT: &str = "BmMjYxmew1w";
const SIGNAL: &str = "kDh-NfxgMtE";
const BROADCAST: &str = "JGgj7Uvrl+A";
const COND_DESTROY: &str = "g+PZd2hiacg";
const NOT_PERMITTED: u64 = 0x8002_0001;
const BUSY: u64 = 0x8002_0010;
const TIMED_OUT: u64 = 0x8002_003c;
const BOUND: Duration = Duration::from_secs(20);
const LONG: u64 = 600_000_000;

type Answer = Result<u64, RegistryError>;

#[derive(Default)]
struct Memory(Mutex<HashMap<u64, u8>>, AtomicU64);

struct ThreadArgs<'a>(u64, &'a [u64], &'a Memory);

impl Args for ThreadArgs<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        let bytes = self.2.0.lock().unwrap();
        for (at, byte) in (address..).zip(output) {
            *byte = bytes.get(&at).copied().unwrap_or(0);
        }
        Ok(())
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        let mut bytes = self.2.0.lock().unwrap();
        bytes.extend((address..).zip(input.iter().copied()));
        Ok(())
    }

    fn map_memory(&self, _: u64, size: u64, _: u32, _: u64, _: u64, _: u64) -> Answer {
        Ok(0x10_0000 + self.2.1.fetch_add(size, Ordering::SeqCst))
    }

    fn guest_call(&self, _: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let (thread, value) = (self.0, 0);
        Ok(GuestCallResult { thread, value })
    }
}

#[derive(Clone)]
struct Fixture(Arc<Registry>, State, Arc<Memory>);

impl Fixture {
    fn new() -> Self {
        let mut registry = Registry::default();
        let state = register(&mut registry).unwrap();
        crate::startup_cond::register(&mut registry, Arc::clone(&state)).unwrap();
        registry.forget_calls().unwrap();
        Self(Arc::new(registry), state, Arc::default())
    }

    fn call(&self, thread: u64, nid: &str, args: &[u64]) -> Answer {
        let args = ThreadArgs(thread, args, &self.2);
        let call = Call {
            backend: Backend::Lift,
            thread,
            module: LIBKERNEL,
            nid,
            caller: 0,
            args: &args,
        };
        match self.0.call(call)? {
            Value::Integer(value) => Ok(value),
            Value::Float(value) => panic!("{nid} returned {value}"),
        }
    }

    fn ok(&self, thread: u64, nid: &str, args: &[u64]) {
        assert_eq!(self.call(thread, nid, args).unwrap(), 0, "{nid} {args:x?}");
    }

    /// Runs `work` on a thread; its result comes through the channel, so a test can be bounded.
    fn start<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Fixture) -> T + Send + 'static,
    ) -> Receiver<T> {
        let (send, result) = channel();
        let fixture = self.clone();
        std::thread::spawn(move || drop(send.send(work(&fixture))));
        result
    }

    fn woken(&self) -> u64 {
        self.1.probe.wakes.load(Ordering::SeqCst)
    }

    /// Waits until exactly `count` untimed waiters are asleep.
    fn asleep(&self, count: u64) {
        let end = Instant::now() + BOUND;
        loop {
            let values = objects(&self.1, "test").unwrap();
            let asleep = self.1.probe.sleeps.load(Ordering::SeqCst) - self.woken();
            drop(values);
            if asleep == count {
                return;
            }
            assert!(Instant::now() < end, "{asleep} asleep, not {count}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Waits until the last thread to fall asleep did so for the only mutex there is.
    fn waits_for_the_mutex(&self) {
        let end = Instant::now() + BOUND;
        loop {
            let values = objects(&self.1, "test").unwrap();
            let mutex = Arc::as_ptr(&values.mutexes.values().next().unwrap().wake);
            if self.1.probe.last.load(Ordering::SeqCst) == mutex.addr() {
                return;
            }
            drop(values);
            assert!(Instant::now() < end, "nobody waits for the mutex");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn result<T>(receiver: &Receiver<T>, what: &str) -> T {
    let result = receiver.recv_timeout(BOUND);
    result.unwrap_or_else(|_| panic!("lost wake-up: {what} did not end"))
}

#[test]
fn nobody_is_woken_for_another_threads_mutex_or_condition() {
    let name = "nobody_is_woken_for_another_threads_mutex_or_condition";
    probe::alone(name, an_unlock_and_a_signal_wake_only_their_own);
}

/// (A waiter may return by itself, rarely. The shared condition variable woke all 16, again and
/// again: 30,000 times.)
fn an_unlock_and_a_signal_wake_only_their_own() {
    let fixture = Fixture::new();
    fixture.ok(1, MUTEX_INIT, &[0x1000, 0]);
    fixture.ok(1, COND_INIT, &[0x1008, 0]);
    let mut waiting = Vec::new();
    for index in 1..=8 {
        let (mutex, other, cond) = (index << 16, (index << 16) + 8, (index << 16) + 16);
        fixture.ok(1, MUTEX_INIT, &[mutex, 0]);
        fixture.ok(1, MUTEX_INIT, &[other, 0]);
        fixture.ok(1, COND_INIT, &[cond, 0]);
        fixture.ok(1, LOCK, &[mutex]);
        waiting.push(fixture.start(move |f| f.call(index + 1, LOCK, &[mutex])));
        waiting.push(fixture.start(move |f| {
            f.ok(index + 9, LOCK, &[other]);
            f.call(index + 9, COND_WAIT, &[cond, other])
        }));
    }
    fixture.asleep(16);
    let before = fixture.woken();
    for _ in 0..1000 {
        fixture.ok(1, LOCK, &[0x1000]);
        fixture.ok(1, UNLOCK, &[0x1000]);
        fixture.ok(1, SIGNAL, &[0x1008]);
        fixture.ok(1, BROADCAST, &[0x1008]);
    }
    std::thread::sleep(Duration::from_millis(100));
    let woken = fixture.woken() - before;
    assert!(woken <= 4, "{woken} wake-ups for other threads' objects");
    fixture.ok(1, UNLOCK, &[1 << 16]);
    assert_eq!(result(&waiting[0], "the freed mutex's waiter").unwrap(), 0);
    fixture.ok(1, SIGNAL, &[(1 << 16) + 16]);
    assert_eq!(result(&waiting[1], "the signalled waiter").unwrap(), 0);
    fixture.asleep(14);
    fixture.1.stop();
    for (index, waiter) in waiting.iter().enumerate().skip(2) {
        let error = result(waiter, &format!("stopped waiter {index}")).unwrap_err();
        assert!(error.to_string().contains(LIFECYCLE_STOP), "{error}");
    }
}

/// A condition wait frees its mutex for that mutex's waiter, keeps its depth, and takes it again
/// before it returns, also after its time has passed.
#[test]
fn a_condition_wait_frees_and_retakes_its_mutex() {
    let fixture = Fixture::new();
    fixture.ok(1, "F8bUHwAG284", &[0x900]);
    fixture.ok(1, "iMp8QpE+XO4", &[0x900, 2]);
    fixture.ok(1, MUTEX_INIT, &[0x1000, 0x900]);
    fixture.ok(1, COND_INIT, &[0x1008, 0]);
    fixture.ok(2, LOCK, &[0x1000]);
    fixture.ok(2, LOCK, &[0x1000]);
    let first = fixture.start(|f| f.call(1, LOCK, &[0x1000]));
    fixture.asleep(1);
    let waiter = fixture.start(|f| f.call(2, COND_WAIT, &[0x1008, 0x1000]));
    assert_eq!(result(&first, "the mutex's waiter").unwrap(), 0);
    fixture.asleep(1);
    fixture.ok(1, SIGNAL, &[0x1008]);
    fixture.waits_for_the_mutex();
    assert!(waiter.try_recv().is_err(), "the mutex is still held");
    assert_eq!(fixture.call(1, COND_DESTROY, &[0x1008]).unwrap(), 0);
    fixture.ok(1, UNLOCK, &[0x1000]);
    assert_eq!(result(&waiter, "the retake").unwrap(), 0);
    assert_eq!(fixture.call(1, TRYLOCK, &[0x1000]).unwrap(), BUSY);
    fixture.ok(1, COND_INIT, &[0x1008, 0]);
    let late = fixture.call(2, COND_TIMEDWAIT, &[0x1008, 0x1000, 1000]);
    assert_eq!(late.unwrap(), TIMED_OUT);
    fixture.ok(2, UNLOCK, &[0x1000]);
    assert_eq!(fixture.call(1, TRYLOCK, &[0x1000]).unwrap(), BUSY);
    fixture.ok(2, UNLOCK, &[0x1000]);
    let third = fixture.call(2, UNLOCK, &[0x1000]).unwrap();
    assert_eq!(third, NOT_PERMITTED);
}
