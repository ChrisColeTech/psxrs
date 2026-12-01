//! A registry with `libSceNgs2`, a guest memory, and the calls the tests repeat: building
//! the graph, a parameter list, one rendered grain.
#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Backend, Call, Registry, RegistryError, Value};

use crate::support::{QueryArgs, fixture_memory};

const LIBRARY: &str = "libSceNgs2";
pub(crate) const BASE: u64 = 0x1000;
pub(crate) const INFO: u64 = BASE;
pub(crate) const OUT: u64 = BASE + 0x80;
pub(crate) const LIST: u64 = BASE + 0x100;
pub(crate) const WAVE: u64 = BASE + 0x1000;
const RENDER: u64 = BASE + 0x3000;
pub(crate) const SYSTEM: u64 = 0x10_0000;
pub(crate) const SAMPLERS: u64 = 0x20_0000;
pub(crate) const MASTERING: u64 = 0x30_0000;

pub(crate) struct Fixture {
    registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    pub fn new() -> Self {
        let mut registry = Registry::default();
        os::register_ngs2(&mut registry).expect("register ngs2");
        Self {
            registry,
            memory: fixture_memory(0x8000),
        }
    }

    pub fn try_call(&self, nid: &str, integers: Vec<u64>) -> Result<Value, RegistryError> {
        let args = QueryArgs {
            integers,
            memory: Arc::clone(&self.memory),
        };
        self.registry.call(Call {
            backend: Backend::Native,
            thread: 1,
            module: LIBRARY,
            nid,
            caller: 0,
            args: &args,
        })
    }

    pub fn call(&self, nid: &str, integers: Vec<u64>) -> u64 {
        match self.try_call(nid, integers).expect("call") {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        }
    }

    pub fn poke(&self, address: u64, bytes: &[u8]) {
        let at = (address - BASE) as usize;
        self.memory.lock().expect("memory")[at..at + bytes.len()].copy_from_slice(bytes);
    }

    pub fn peek(&self, address: u64, length: usize) -> Vec<u8> {
        let at = (address - BASE) as usize;
        self.memory.lock().expect("memory")[at..at + length].to_vec()
    }

    pub fn word(&self, address: u64) -> u64 {
        u64::from_le_bytes(self.peek(address, 8).try_into().expect("u64"))
    }

    /// Creates a system at `SYSTEM`, 256 samplers at `SAMPLERS` and a mastering rack.
    pub fn graph(&self) {
        self.poke(INFO, &SYSTEM.to_le_bytes());
        assert_eq!(self.call("koBbCMvOKWw", vec![0, INFO, OUT]), 0);
        assert_eq!(self.word(OUT), SYSTEM);
        for (rack, id) in [(SAMPLERS, 0x1000), (MASTERING, 0x3000)] {
            self.poke(INFO, &rack.to_le_bytes());
            assert_eq!(self.call("cLV4aiT9JpA", vec![SYSTEM, id, 0, INFO, OUT]), 0);
            assert_eq!(self.word(OUT), rack);
        }
    }

    /// `sceNgs2VoiceControl` with a list built from `(id, body)` blocks.
    pub fn control(&self, voice: u64, blocks: &[(u32, Vec<u8>)]) -> Result<Value, RegistryError> {
        let mut list = Vec::new();
        for (index, (id, body)) in blocks.iter().enumerate() {
            let size = (8 + body.len()) as u16;
            let next = if index + 1 == blocks.len() { 0 } else { size };
            list.extend_from_slice(&size.to_le_bytes());
            list.extend_from_slice(&next.to_le_bytes());
            list.extend_from_slice(&id.to_le_bytes());
            list.extend_from_slice(body);
        }
        self.poke(LIST, &list);
        self.try_call("uu94irFOGpA", vec![voice, LIST])
    }

    /// Renders one grain into a buffer of `channels` of type `kind`; its bytes.
    pub fn render(&self, kind: u32, channels: u32) -> Vec<u8> {
        let bytes = 256 * channels as usize * if kind == 0x12 { 2 } else { 4 };
        let mut info = Vec::new();
        info.extend_from_slice(&RENDER.to_le_bytes());
        info.extend_from_slice(&(bytes as u64).to_le_bytes());
        info.extend_from_slice(&kind.to_le_bytes());
        info.extend_from_slice(&channels.to_le_bytes());
        self.poke(INFO, &info);
        assert_eq!(self.call("i0VnXM-C9fc", vec![SYSTEM, INFO, 1]), 0);
        self.peek(RENDER, bytes)
    }

    /// A waveform-blocks body: one block of `frames` frames of the data at `WAVE`, its block
    /// array placed in memory past the parameter list.
    pub fn blocks(&self, bytes: u64, repeats: u32, frames: u32) -> Vec<u8> {
        let array = LIST + 0x400;
        let mut block = 0u64.to_le_bytes().to_vec();
        block.extend_from_slice(&bytes.to_le_bytes());
        block.extend_from_slice(&words(&[repeats, 0, frames, 0, 0, 0]));
        self.poke(array, &block);
        let mut body = WAVE.to_le_bytes().to_vec();
        body.extend_from_slice(&words(&[0, 1]));
        body.extend_from_slice(&array.to_le_bytes());
        body
    }
}

pub(crate) fn words(values: &[u32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}
