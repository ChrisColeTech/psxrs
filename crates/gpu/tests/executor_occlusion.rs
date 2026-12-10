#![allow(clippy::expect_used)]

//! The occlusion query's pixel-pipe events (`executor/memory.rs::event`), as shadPS4 does them.

use std::sync::Mutex;

use gpu::{Draw, Error, Executor, Flush, Registers, Renderer};
use os::{GuestAccess, RegistryError};

/// Guest memory from address 0x1000.
struct Memory(Mutex<Vec<u8>>);

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().expect("memory");
        let start = (address - 0x1000) as usize;
        let source = memory.get(start..start + bytes.len());
        bytes.copy_from_slice(source.ok_or_else(|| RegistryError::new("test", "read", "range"))?);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().expect("memory");
        let start = (address - 0x1000) as usize;
        let target = memory.get_mut(start..start + bytes.len());
        target
            .ok_or_else(|| RegistryError::new("test", "write", "range"))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

/// Keeps the ranges the executor says it wrote.
#[derive(Default)]
struct Recorder(Vec<Option<(u64, u64)>>);

impl Renderer for Recorder {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        Ok(())
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }

    fn guest_wrote(&mut self, range: Option<(u64, u64)>) {
        self.0.push(range);
    }
}

fn event(control: u32, address: u32) -> Vec<u32> {
    let header = 3 << 30 | 2 << 16 | 0x46 << 8;
    vec![header, control, address, 0]
}

fn count(memory: &Memory, at: u64) -> u64 {
    let mut bytes = [0u8; 8];
    memory.read(at, &mut bytes).expect("count");
    u64::from_le_bytes(bytes)
}

/// Control and reset write nothing; each dump writes the running count, valid, into the first
/// count of each of the 8 pairs and steps it, so a query's end minus its begin is never zero.
#[test]
fn a_pixel_pipe_dump_writes_a_valid_rising_count_to_each_pair() {
    let memory = Memory(Mutex::new(vec![0; 0x400]));
    let mut executor = Executor::new().expect("executor");
    let mut recorder = Recorder::default();
    let index = 1 << 8;
    let packets = [
        event(56 | index, 0x1000),
        event(57 | index, 0x1000),
        event(57 | index, 0x1008),
        event(58 | index, 0x1000),
    ];
    executor
        .run(&packets.concat(), &memory, &mut recorder)
        .expect("run");
    let valid = 1u64 << 63;
    for pair in 0..8 {
        assert_eq!(count(&memory, 0x1000 + pair * 16), valid);
        assert_eq!(count(&memory, 0x1008 + pair * 16), valid | 0x2ff_ffff);
    }
    assert_eq!(count(&memory, 0x1080), 0, "past the pairs");
    assert_eq!(recorder.0, [Some((0x1000, 120)), Some((0x1008, 120))]);
}
