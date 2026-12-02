//! Synthetic constant and draw buffers, guest memory from `BASE`, and a renderer that records
//! what one word of that memory held at each draw.

#![allow(dead_code, clippy::expect_used)]

use std::sync::Mutex;

use gpu::{Draw, Error, Executor, Flush, Registers, Renderer};
use os::{GuestAccess, RegistryError};

pub const BASE: u64 = 0x1000;
/// The ring slot the draws read.
pub const SLOT: u64 = 0x1100;
pub const RAM: u32 = 48 << 10;

pub struct Memory(pub Mutex<Vec<u8>>);

impl Memory {
    pub fn new() -> Self {
        Self(Mutex::new(vec![0; 0x2_0000]))
    }

    pub fn word(&self, address: u64) -> u32 {
        let mut bytes = [0u8; 4];
        self.read(address, &mut bytes).expect("word");
        u32::from_le_bytes(bytes)
    }

    pub fn put(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.write(address, &bytes).expect("put");
    }
}

fn range(address: u64, count: usize, size: usize) -> Result<std::ops::Range<usize>, RegistryError> {
    let start = address.checked_sub(BASE).map(|start| start as usize);
    start
        .filter(|start| *start <= size && count <= size - start)
        .map(|start| start..start + count)
        .ok_or_else(|| RegistryError::new("test", "memory", format!("{address:#x}")))
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().expect("memory");
        bytes.copy_from_slice(&memory[range(address, bytes.len(), memory.len())?]);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().expect("memory");
        let range = range(address, bytes.len(), memory.len())?;
        memory[range].copy_from_slice(bytes);
        Ok(())
    }
}

#[derive(Default)]
pub struct Seen(pub Vec<u32>);

impl Renderer for Seen {
    fn draw(&mut self, _: &Registers, _: &Draw, memory: &dyn GuestAccess) -> Result<(), Error> {
        let mut bytes = [0u8; 4];
        let read = memory.read(SLOT, &mut bytes);
        read.map_err(|error| Error::Guest(error.to_string()))?;
        self.0.push(u32::from_le_bytes(bytes));
        Ok(())
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }
}

pub fn operation(opcode: u32, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | opcode << 8;
    [&[header], body].concat()
}

pub fn write(offset: u32, values: &[u32]) -> Vec<u32> {
    operation(0x81, &[&[offset], values].concat())
}

pub fn dump(offset: u32, count: u32, address: u64) -> Vec<u32> {
    operation(
        0x83,
        &[offset, count, address as u32, (address >> 32) as u32],
    )
}

pub fn load(address: u64, count: u32, offset: u32) -> Vec<u32> {
    operation(
        0x80,
        &[address as u32, (address >> 32) as u32, count, offset],
    )
}

pub fn count_constants() -> Vec<u32> {
    operation(0x84, &[0])
}

pub fn wait_for_draws(difference: u32) -> Vec<u32> {
    operation(0x88, &[difference])
}

/// The constant engine puts `value` in the slot and says so.
pub fn publish(value: u32) -> Vec<u32> {
    [write(0, &[value]), dump(0, 1, SLOT), count_constants()].concat()
}

pub fn draw_only() -> Vec<u32> {
    operation(0x2d, &[3, 2])
}

pub fn wait_for_constants() -> Vec<u32> {
    operation(0x86, &[0])
}

pub fn count_draws() -> Vec<u32> {
    operation(0x85, &[0])
}

/// A draw as the documents order one: after its constants, and counted.
pub fn draw() -> Vec<u32> {
    [wait_for_constants(), draw_only(), count_draws()].concat()
}

/// Runs one pair and returns what its draws saw.
pub fn pair(
    executor: &mut Executor,
    draws: &[Vec<u32>],
    constants: &[Vec<u32>],
    memory: &Memory,
) -> Result<Vec<u32>, Error> {
    let mut seen = Seen::default();
    let constants = (0x9000, constants.concat());
    executor.run_pair(&draws.concat(), constants, memory, &mut seen)?;
    Ok(seen.0)
}

/// A pair that must stop: the reason.
pub fn stop(
    executor: &mut Executor,
    draws: &[Vec<u32>],
    constants: &[Vec<u32>],
    memory: &Memory,
) -> String {
    pair(executor, draws, constants, memory)
        .expect_err("the pair stops")
        .to_string()
}
