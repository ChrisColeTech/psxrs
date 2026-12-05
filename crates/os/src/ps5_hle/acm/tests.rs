#![allow(clippy::expect_used, clippy::unwrap_used)]

//! libSceAcm over a guest memory: contexts, batches (kept until started, then run in order,
//! waited on), and the DSP jobs' arithmetic and records.

mod dsp_math;
mod fft_jobs;
mod reverb_jobs;

use std::sync::{Arc, Mutex};

use super::Acm;
use crate::{Args, RegistryError};

struct Guest {
    integers: Vec<u64>,
    stack: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }
    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.memory.lock().unwrap();
        let at = address as usize;
        let bytes = memory
            .get(at..at + out.len())
            .ok_or_else(|| RegistryError::new("t", "read", ""))?;
        out.copy_from_slice(bytes);
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.memory.lock().unwrap();
        let at = address as usize;
        let place = memory
            .get_mut(at..at + bytes.len())
            .ok_or_else(|| RegistryError::new("t", "write", ""))?;
        place.copy_from_slice(bytes);
        Ok(())
    }
}

type Call = fn(&Acm, &dyn Args) -> Result<u64, RegistryError>;

const OUT: u64 = 0x80;
const INFOS: u64 = 0x100;
const INFO: u64 = 0x180;
const BUFFER: u64 = 0x1000;

struct Fixture {
    acm: Acm,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    /// Memory of 512 KiB, a context (1) and a batch info at `INFO` over `size` bytes.
    fn new(size: u64) -> Self {
        let fixture = Self {
            acm: Acm::new(),
            memory: Arc::new(Mutex::new(vec![0; 0x80000])),
        };
        assert_eq!(fixture.call(Acm::context_create, &[OUT], &[]), 0);
        assert_eq!(fixture.word(OUT) as u32, 1);
        fixture.reset(size);
        fixture.put_words(INFOS, &[INFO]);
        fixture
    }
    fn reset(&self, size: u64) {
        self.put_words(INFO, &[BUFFER, 0, size]);
    }
    fn try_call(&self, call: Call, integers: &[u64], stack: &[u64]) -> Result<u64, RegistryError> {
        let guest = Guest {
            integers: integers.to_vec(),
            stack: stack.to_vec(),
            memory: Arc::clone(&self.memory),
        };
        call(&self.acm, &guest)
    }
    fn call(&self, call: Call, integers: &[u64], stack: &[u64]) -> u64 {
        self.try_call(call, integers, stack).expect("no stop")
    }
    fn start(&self) -> u64 {
        self.call(Acm::start_buffers, &[1, 0, INFOS, 0, OUT], &[])
    }
    fn put(&self, address: u64, bytes: &[u8]) {
        self.memory.lock().unwrap()[address as usize..address as usize + bytes.len()]
            .copy_from_slice(bytes);
    }
    fn put_words(&self, address: u64, words: &[u64]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.put(address, &bytes);
    }
    fn put_u32s(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.put(address, &bytes);
    }
    fn put_floats(&self, address: u64, values: &[f32]) {
        let bytes: Vec<u8> = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        self.put(address, &bytes);
    }
    fn bytes(&self, address: u64, count: usize) -> Vec<u8> {
        self.memory.lock().unwrap()[address as usize..address as usize + count].to_vec()
    }
    fn word(&self, address: u64) -> u64 {
        u64::from_le_bytes(self.bytes(address, 8).try_into().unwrap())
    }
    fn floats(&self, address: u64, count: usize) -> Vec<f32> {
        let bytes = self.bytes(address, count * 4);
        let words = bytes.as_chunks::<4>().0.iter();
        words.map(|word| f32::from_le_bytes(*word)).collect()
    }
}

#[test]
fn contexts_count_from_one_and_go_once() {
    let fixture = Fixture::new(0x100);
    assert_eq!(fixture.call(Acm::context_create, &[0], &[]), 0x8194_0006);
    assert_eq!(fixture.call(Acm::context_create, &[OUT], &[]), 0);
    assert_eq!(fixture.word(OUT) as u32, 2);
    assert_eq!(fixture.call(Acm::context_destroy, &[2], &[]), 0);
    assert_eq!(fixture.call(Acm::context_destroy, &[2], &[]), 0x8194_0002);
    assert_eq!(fixture.call(Acm::batch_wait, &[2, 1, 0], &[]), 0x8194_0002);
}

#[test]
fn starts_check_their_arguments_and_waits_find_started_batches_done() {
    let fixture = Fixture::new(0x100);
    let start = |integers: &[u64]| fixture.try_call(Acm::start_buffers, integers, &[]);
    assert_eq!(start(&[1, 0, 0, 0, OUT]), Ok(0x8194_0006), "no infos");
    assert_eq!(start(&[1, 0, INFOS, 0, 0]), Ok(0x8194_0006), "no batch");
    assert_eq!(
        start(&[1, 0, INFOS, 0x40, OUT]),
        Ok(0x8194_0006),
        "an error block"
    );
    assert_eq!(start(&[7, 0, INFOS, 0, OUT]), Ok(0x8194_0002), "no context");
    let stopped = start(&[1, 2, INFOS, 0, OUT]).expect_err("only 0 is known");
    assert!(stopped.detail.contains("second argument 2"), "{stopped}");
    let wait = |batch| fixture.try_call(Acm::batch_wait, &[1, batch, 0], &[]);
    assert!(wait(1).is_err(), "no batch started yet");
    assert_eq!(fixture.start(), 0);
    assert_eq!(fixture.word(OUT) as u32, 1);
    assert_eq!(fixture.start(), 0);
    assert_eq!(fixture.word(OUT) as u32, 2);
    assert_eq!(wait(1), Ok(0));
    assert_eq!(wait(2), Ok(0));
    assert_eq!(wait(2), Ok(0), "a finished batch stays finished");
    assert!(wait(3).is_err(), "never started");
}
