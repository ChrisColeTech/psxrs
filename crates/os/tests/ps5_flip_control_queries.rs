#![allow(clippy::expect_used)]

//! The PS5 VideoOut calls GTA VI adds on the one port: no flip master to set or clear, latency
//! start points, the wait before input (by queued flips; by flip argument stops by name), and
//! a buffer set's attribute submitted again unchanged (a change stops by name).

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
mod video_out_fixture;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, RegistryError, Value};
use support::vec_memory;
use video_out_fixture::{Fixture, fixture};

const OPEN: &str = "Up36PTk687E";
const SET_MASTER: &str = "WkYtyOg30do";
const CLEAR_MASTER: &str = "T0ynQY3mH-0";
const START_POINT: &str = "MCJ8SkzsQxY";
const WAIT: &str = "eb-gvTYQcoY";
const CHANGE: &str = "HuViW4HnrOw";
const INVALID_HANDLE: u64 = 0x8029_000b;
const UNSUPPORTED: u64 = 0x8029_001c;
const CONTROL: u64 = 0x1100;
const TIMEOUT: u64 = 0x1140;
const ATTRIBUTE: u64 = 0x1000;
const BUFFERS: u64 = 0x1060;

struct Raw([u64; 6], Arc<Mutex<Vec<u8>>>);

impl Args for Raw {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        Some(0)
    }
    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.1, address, bytes)
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.1, address, bytes)
    }
}

fn call(fixture: &Fixture, nid: &str, integers: [u64; 6]) -> Result<u64, RegistryError> {
    let args = Raw(integers, Arc::clone(&fixture.memory));
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libSceVideoOut",
        nid,
        caller: 0x4000,
        args: &args,
    };
    match fixture.registry.call(call)? {
        Value::Integer(value) => Ok(value),
        Value::Float(_) => unreachable!("integer result"),
    }
}

fn put(fixture: &Fixture, address: u64, value: u64) {
    vec_memory::write(&fixture.memory, address, &value.to_le_bytes()).expect("put");
}

fn control(fixture: &Fixture, words: [u64; 4]) {
    for (index, word) in (0..).zip(words) {
        put(fixture, CONTROL + index * 8, word);
    }
}

#[test]
fn one_port_has_no_flip_master_and_waits_by_queued_flips() {
    let fixture = fixture();
    assert_eq!(
        call(&fixture, SET_MASTER, [1, 1, 0, 0, 0, 0]),
        Ok(INVALID_HANDLE)
    );
    assert_eq!(
        call(&fixture, START_POINT, [1, 7, 0, 0, 0, 0]),
        Ok(INVALID_HANDLE)
    );
    assert_eq!(fixture.video(OPEN, vec![0xff, 0, 0, 0]), 1);
    assert_eq!(
        call(&fixture, SET_MASTER, [1, 1, 0, 0, 0, 0]),
        Ok(UNSUPPORTED)
    );
    assert_eq!(
        call(&fixture, SET_MASTER, [1, 2, 0, 0, 0, 0]),
        Ok(INVALID_HANDLE)
    );
    assert_eq!(
        call(&fixture, CLEAR_MASTER, [1, 0, 0, 0, 0, 0]),
        Ok(UNSUPPORTED)
    );
    assert_eq!(
        call(&fixture, CLEAR_MASTER, [2, 0, 0, 0, 0, 0]),
        Ok(INVALID_HANDLE)
    );
    assert_eq!(call(&fixture, START_POINT, [1, 7, 0, 0, 0, 0]), Ok(0));
    // Nothing is queued: a wait for at most 0 queued flips is met, then 1 ms more.
    control(&fixture, [0, 0, 1000, 0]);
    put(&fixture, TIMEOUT, 500_000);
    assert_eq!(call(&fixture, WAIT, [1, CONTROL, TIMEOUT, 0, 0, 0]), Ok(0));
    let mut left = [0u8; 4];
    vec_memory::read(&fixture.memory, TIMEOUT, &mut left).expect("left");
    let left = u32::from_le_bytes(left);
    assert!(left > 0 && left < 500_000, "{left}");
    // The extra time is longer than the timeout.
    put(&fixture, TIMEOUT, 10);
    assert_eq!(
        call(&fixture, WAIT, [1, CONTROL, TIMEOUT, 0, 0, 0]),
        Ok(0x8002_003c)
    );
    assert_eq!(call(&fixture, WAIT, [1, 0, 0, 0, 0, 0]), Ok(0x8029_0002));
    assert_eq!(
        call(&fixture, WAIT, [2, CONTROL, 0, 0, 0, 0]),
        Ok(INVALID_HANDLE)
    );
    for words in [
        [2, 0, 0, 0],
        [1 << 32, 0, 0, 0],
        [0, u64::MAX, 0, 0],
        [0, 0, 100_001, 0],
    ] {
        control(&fixture, words);
        let answer = call(&fixture, WAIT, [1, CONTROL, 0, 0, 0, 0]);
        assert_eq!(answer, Ok(0x8029_0001), "{words:x?}");
    }
    control(&fixture, [1, 3, 0, 0]);
    let error = call(&fixture, WAIT, [1, CONTROL, 0, 0, 0, 0]).expect_err("by argument");
    assert!(error.detail.contains("argument 3"), "{error}");
}

#[test]
fn a_set_is_given_its_own_attribute_again() {
    let fixture = fixture();
    let change = |integers| call(&fixture, CHANGE, integers);
    assert_eq!(change([1, 0, ATTRIBUTE, 0, 0, 0]), Ok(INVALID_HANDLE));
    assert_eq!(fixture.video(OPEN, vec![0xff, 0, 0, 0]), 1);
    let set = [ATTRIBUTE, 0x8000_0000_2200_0000, 0, 1920, 1080, 0];
    assert_eq!(call(&fixture, "PjS5uASwcV8", set), Ok(0));
    put(&fixture, BUFFERS, 0x8_2000_0000);
    assert_eq!(
        change([1, 0, ATTRIBUTE, 0, 0, 0]),
        Ok(0x8029_000a),
        "not registered"
    );
    let register = [1, 0, 0, BUFFERS, 1, ATTRIBUTE];
    assert_eq!(call(&fixture, "rKBUtgRrtbk", register), Ok(0));
    assert_eq!(change([1, 0, 0, 0, 0, 0]), Ok(0x8029_001a), "no attribute");
    assert_eq!(change([1, 4, ATTRIBUTE, 0, 0, 0]), Ok(0x8029_000a), "set 4");
    assert_eq!(
        change([1, 0, ATTRIBUTE, 0x10, 0, 0]),
        Ok(0x8029_001a),
        "an option"
    );
    assert_eq!(change([1, 0, ATTRIBUTE, 0, 0, 0]), Ok(0));
    put(&fixture, ATTRIBUTE + 16, 720);
    let error = change([1, 0, ATTRIBUTE, 0, 0, 0]).expect_err("a new height");
    assert!(error.detail.contains("present path"), "{error}");
}
