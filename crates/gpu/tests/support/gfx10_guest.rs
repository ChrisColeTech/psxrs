//! A title's memory and display for the gfx10 queue with no device: guest memory from `BASE`,
//! the label at each flip, and the packets the tests build.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use gpu::Gfx10Queue;
use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};

pub const BASE: u64 = 0x1000;
pub const LABEL: u64 = 0x1800;

#[derive(Clone, Default)]
pub struct Title {
    memory: Arc<Mutex<Vec<u8>>>,
    flips: Arc<Mutex<Vec<u32>>>,
}

impl GuestAccess for Title {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = (address - BASE) as usize;
        let memory = self.memory.lock().expect("memory");
        bytes.copy_from_slice(&memory[start..start + bytes.len()]);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let start = (address - BASE) as usize;
        let mut memory = self.memory.lock().expect("memory");
        memory[start..start + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
}

impl AgcDisplay for Title {
    fn buffers(&self) -> Result<Vec<(usize, u64)>, RegistryError> {
        Ok(Vec::new())
    }

    fn wait_safe(&self, _: u32, _: u32) -> Result<(), RegistryError> {
        Ok(())
    }

    fn flip(&self, _: u32, _: u32, _: u32, _: i64) -> Result<(), RegistryError> {
        let label = self.word(LABEL);
        self.flips.lock().expect("flips").push(label);
        Ok(())
    }
}

impl Title {
    pub fn new() -> Self {
        let title = Self::default();
        *title.memory.lock().expect("memory") = vec![0; 0x1000];
        title
    }

    pub fn put(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.write(address, &bytes).expect("put");
    }

    pub fn word(&self, address: u64) -> u32 {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes).expect("word");
        u32::from_le_bytes(bytes)
    }

    pub fn submit(&self, packets: &[Vec<u32>]) -> Result<(), RegistryError> {
        let words = packets.concat();
        self.put(BASE, &words);
        let buffer = CommandBuffer {
            address: BASE,
            bytes: words.len() as u32 * 4,
        };
        Gfx10Queue::new().submit(buffer, self, self)
    }

    /// The packets as a compute buffer on compute queue `queue` of `gpu`.
    pub fn compute(
        &self,
        gpu: &Gfx10Queue,
        queue: u32,
        packets: &[Vec<u32>],
    ) -> Result<(), RegistryError> {
        let words = packets.concat();
        self.put(BASE, &words);
        let buffer = CommandBuffer {
            address: BASE,
            bytes: words.len() as u32 * 4,
        };
        gpu.submit_compute(queue, buffer, self, self)
    }

    pub fn flips(&self) -> Vec<u32> {
        self.flips.lock().expect("flips").clone()
    }
}

pub fn packet(opcode: u32, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | opcode << 8;
    [&[header], body].concat()
}

pub fn write(value: u32) -> Vec<u32> {
    packet(0x37, &[0x500, LABEL as u32, 0, value])
}

pub fn flip() -> Vec<u32> {
    let mut words = packet(0x10, &[1, 2, 1, 7, 0]);
    words[0] |= 0x17 << 2;
    words
}
