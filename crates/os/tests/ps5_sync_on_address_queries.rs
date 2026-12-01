#![allow(clippy::expect_used)]

//! `sceKernelSyncOnAddressWait` / `Wake`: the wait compares, sleeps, times out, wakes on a
//! wake of its word and on a changed word.

mod support;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use os::{Args, Backend, Call, Registry, RegistryError, Value};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

/// Only a test that fails reaches this.
const LIMIT: Duration = Duration::from_secs(20);

const WAIT: &str = "Hc4CaR6JBL0";
const WAKE: &str = "q2y-wDIVWZA";
const WORD: u64 = 0x1010;
const TIMEOUT: u64 = 0x1020;
const INVALID: u64 = 0x8002_0016;
const FAULT: u64 = 0x8002_000e;
const TIMED_OUT: u64 = 0x8002_003c;

fn call(registry: &Registry, memory: &Arc<Mutex<Vec<u8>>>, nid: &str, args: Vec<u64>) -> u64 {
    query(registry, "libkernel", nid, args, memory)
}

fn set(memory: &Arc<Mutex<Vec<u8>>>, address: u64, value: u32) {
    let at = (address - 0x1000) as usize;
    memory.lock().expect("memory")[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn arguments_are_checked_and_a_different_word_returns_at_once() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    set(&memory, WORD, 7);
    assert_eq!(call(&registry, &memory, WAIT, vec![0, 7, 0, 0]), INVALID);
    assert_eq!(
        call(&registry, &memory, WAIT, vec![WORD + 2, 7, 0, 0]),
        INVALID
    );
    assert_eq!(
        call(&registry, &memory, WAIT, vec![0x9000_0000, 7, 0, 0]),
        FAULT
    );
    assert_eq!(call(&registry, &memory, WAIT, vec![WORD, 8, 0, 0]), 0);
    // Only the low 32 bits of the comparand are compared.
    assert_eq!(
        call(&registry, &memory, WAIT, vec![WORD, 0xff_0000_0008, 0, 0]),
        0
    );
    assert_eq!(call(&registry, &memory, WAKE, vec![0, 1]), INVALID);
    assert_eq!(
        call(&registry, &memory, WAKE, vec![WORD, (-1i32) as u32 as u64]),
        INVALID
    );
    assert_eq!(call(&registry, &memory, WAKE, vec![WORD, 0]), 0);
    assert_eq!(call(&registry, &memory, WAKE, vec![WORD, 1]), 0);
}

#[test]
fn an_equal_word_times_out() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    set(&memory, WORD, 7);
    set(&memory, TIMEOUT, 30_000);
    let started = Instant::now();
    assert_eq!(
        call(&registry, &memory, WAIT, vec![WORD, 7, TIMEOUT, 0]),
        TIMED_OUT
    );
    assert!(started.elapsed() >= Duration::from_millis(30));
}

/// `Wait32` is the plain wait; `Wait64` compares all eight bytes and needs their alignment.
#[test]
fn the_sized_waits_compare_their_own_width() {
    const WAIT32: &str = "B2n8aDorSH4";
    const WAIT64: &str = "PZQhiiLXRFs";
    let registry = fixture_registry();
    let memory = fixture_memory(0x40);
    set(&memory, WORD, 7);
    set(&memory, WORD + 4, 1);
    set(&memory, TIMEOUT, 1_000);
    let wait = |nid, address, value| call(&registry, &memory, nid, vec![address, value, TIMEOUT]);
    assert_eq!(wait(WAIT32, WORD, 7), TIMED_OUT);
    assert_eq!(wait(WAIT32, WORD + 4, 7), 0);
    assert_eq!(wait(WAIT64, WORD, 7), 0);
    assert_eq!(wait(WAIT64, WORD, 0x1_0000_0007), TIMED_OUT);
    assert_eq!(wait(WAIT64, WORD + 4, 1), INVALID);
}

/// A wait's arguments. They say when the wait reads the word for the first time: it holds the
/// sleepers' lock from before that read until it sleeps, and a wake takes the same lock. So a
/// wake that is made after this was said finds the thread asleep.
struct Sleeper {
    query: QueryArgs,
    looked: Mutex<Option<Sender<()>>>,
}

impl Args for Sleeper {
    fn integer(&self, index: usize) -> Option<u64> {
        self.query.integer(index)
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        let result = self.query.read_memory(address, output);
        if address == WORD
            && let Some(looked) = self.looked.lock().expect("looked").take()
        {
            let _ = looked.send(());
        }
        result
    }
}

/// Three threads that wait on the word and are asleep; what each one's wait ends with comes
/// through the channel, so nothing here waits for them without a limit.
fn three_asleep(registry: &Arc<Registry>, timeout: u64) -> Receiver<Result<Value, RegistryError>> {
    let memory = fixture_memory(0x40);
    set(&memory, WORD, 7);
    set(&memory, TIMEOUT, u32::MAX);
    let (looked, looks) = channel();
    let (ended, answers) = channel();
    for _ in 0..3 {
        let integers = vec![WORD, 7, timeout, 0];
        let memory = Arc::clone(&memory);
        let args = Sleeper {
            query: QueryArgs { integers, memory },
            looked: Mutex::new(Some(looked.clone())),
        };
        let (registry, ended) = (Arc::clone(registry), ended.clone());
        std::thread::spawn(move || {
            let _ = ended.send(registry.call(Call {
                backend: Backend::Native,
                thread: 1,
                module: "libkernel",
                nid: WAIT,
                caller: 0x4000,
                args: &args,
            }));
        });
    }
    for _ in 0..3 {
        looks.recv_timeout(LIMIT).expect("a thread's first look");
    }
    answers
}

/// Three sleepers on one word, with and without a timeout: a wake releases exactly as many as it
/// names. The stop then ends the others' waits. A wait looks for its release before the stop, so
/// one that was released too would still answer 0.
#[test]
fn a_wake_releases_the_count_it_names() {
    let memory = fixture_memory(0x40);
    for timeout in [0, TIMEOUT] {
        for (count, released) in [(1, 1), (2, 2), (i32::MAX as u64, 3)] {
            let registry = Arc::new(fixture_registry());
            let answers = three_asleep(&registry, timeout);
            let answer = || answers.recv_timeout(LIMIT).expect("a sleeper's end");
            assert_eq!(call(&registry, &memory, WAKE, vec![WORD, count]), 0);
            for _ in 0..released {
                assert_eq!(answer().expect("released"), Value::Integer(0));
            }
            registry.stop_lifecycle();
            for _ in released..3 {
                let error = answer().expect_err("only the stop ends it");
                assert!(error.to_string().contains(os::LIFECYCLE_STOP), "{error}");
            }
        }
    }
}

/// A store without a wake also releases an untimed sleeper: the word is looked at again.
#[test]
fn a_changed_word_releases_the_sleeper() {
    let registry = Arc::new(fixture_registry());
    let memory = fixture_memory(0x40);
    set(&memory, WORD, 7);
    let sleeper = {
        let (registry, memory) = (Arc::clone(&registry), Arc::clone(&memory));
        std::thread::spawn(move || call(&registry, &memory, WAIT, vec![WORD, 7, 0, 0]))
    };
    std::thread::sleep(Duration::from_millis(60));
    set(&memory, WORD, 8);
    assert_eq!(sleeper.join().expect("sleeper"), 0);
}

/// A lifecycle stop breaks a sleeper with the named refusal, never a modeled result.
#[test]
fn a_lifecycle_stop_breaks_the_wait() {
    let registry = Arc::new(fixture_registry());
    let memory = fixture_memory(0x40);
    set(&memory, WORD, 7);
    let sleeper = {
        let (registry, memory) = (Arc::clone(&registry), Arc::clone(&memory));
        std::thread::spawn(move || {
            let args = support::QueryArgs {
                integers: vec![WORD, 7, 0, 0],
                memory,
            };
            registry.call(os::Call {
                backend: os::Backend::Native,
                thread: 1,
                module: "libkernel",
                nid: WAIT,
                caller: 0x4000,
                args: &args,
            })
        })
    };
    std::thread::sleep(Duration::from_millis(60));
    registry.stop_lifecycle();
    let error = sleeper.join().expect("sleeper").expect_err("stop refusal");
    assert!(error.to_string().contains(os::LIFECYCLE_STOP), "{error}");
}
