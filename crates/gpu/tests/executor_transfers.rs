#![allow(clippy::expect_used)]

use std::sync::Mutex;

use gpu::{Draw, Error, Executor, Flush, Registers, Renderer};
use os::{GuestAccess, RegistryError};

/// Guest memory from address 0x1000.
struct Memory(Mutex<Vec<u8>>);

impl Memory {
    fn bytes(&self, address: u64, count: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; count];
        self.read(address, &mut bytes).expect("bytes");
        bytes
    }
}

impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.0.lock().expect("memory");
        let start = address.wrapping_sub(0x1000) as usize;
        let source = memory.get(start..start + bytes.len());
        bytes.copy_from_slice(source.ok_or_else(|| RegistryError::new("test", "read", "range"))?);
        Ok(())
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.0.lock().expect("memory");
        let start = address.wrapping_sub(0x1000) as usize;
        let target = memory.get_mut(start..start + bytes.len());
        target
            .ok_or_else(|| RegistryError::new("test", "write", "range"))?
            .copy_from_slice(bytes);
        Ok(())
    }
}

#[derive(Default)]
struct NoDraws {
    /// The device's GDS the executor's DMA legs read and write.
    gds: Vec<u8>,
}

impl Renderer for NoDraws {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        Err(Error::Unsupported("a draw in a transfer test".to_owned()))
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }

    fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        let at = usize::try_from(offset).map_err(|_| Error::Request("a GDS offset".to_owned()))?;
        self.gds.resize((at + bytes.len()).max(0x10000), 0);
        self.gds[at..at + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        let at = usize::try_from(offset).map_err(|_| Error::Request("a GDS offset".to_owned()))?;
        self.gds.resize((at + bytes.len()).max(0x10000), 0);
        bytes.copy_from_slice(&self.gds[at..at + bytes.len()]);
        Ok(())
    }
}

fn operation(opcode: u8, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | u32::from(opcode) << 8;
    [&[header], body].concat()
}

const FROM_MEMORY: u32 = 0;
const FROM_MEMORY_THROUGH_CACHE: u32 = 3 << 29;
const FROM_THE_PACKET: u32 = 2 << 29;

/// `IT_DMA_DATA` copies memory to memory, fills memory with the packet's word, and writes
/// into register space (advancing, or staying on one register as Gnmx's cache warming does).
#[test]
fn dma_transfers_copy_fill_and_reach_registers() {
    let memory = Memory(Mutex::new((0..=255).cycle().take(0x400).collect()));
    let mut executor = Executor::new().expect("executor");
    let to_register = 1 << 27;
    let packets = [
        operation(0x50, &[FROM_MEMORY, 0x1010, 0, 0x1100, 0, 6]),
        operation(0x50, &[FROM_THE_PACKET, 0xa1b2_c3d4, 0, 0x1200, 0, 10]),
        // two words into context registers 0xa2f0 and 0xa2f1
        operation(
            0x50,
            &[FROM_MEMORY, 0x1020, 0, 0xa2f0 * 4, 0, to_register | 8],
        ),
        // 140 bytes into the one register at byte offset 0x3022c, read through the cache
        operation(
            0x50,
            &[
                FROM_MEMORY_THROUGH_CACHE,
                0x1000,
                0,
                0x3022c,
                0,
                0x2820_008c,
            ],
        ),
    ];
    executor
        .run(&packets.concat(), &memory, &mut NoDraws::default())
        .expect("run");
    let copied = [0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x06];
    assert_eq!(memory.bytes(0x1100, 7), copied, "six bytes, then memory");
    let filled = [
        0xd4, 0xc3, 0xb2, 0xa1, 0xd4, 0xc3, 0xb2, 0xa1, 0xd4, 0xc3, 0x0a,
    ];
    assert_eq!(memory.bytes(0x1200, 11), filled, "ten bytes, then memory");
    let registers = executor.registers();
    assert_eq!(registers.get(0xa2f0), 0x2322_2120);
    assert_eq!(registers.get(0xa2f1), 0x2726_2524);
    assert_eq!(
        registers.get(0x3022c / 4),
        0x8b8a_8988,
        "the last word read"
    );
    assert_eq!(
        memory.bytes(0x1000, 4),
        [0, 1, 2, 3],
        "the source is untouched"
    );
}

/// The GDS is a built 64 KiB buffer now; a register source still stops by name.
#[test]
fn dma_transfers_reach_the_gds_and_register_sources_stop_by_name() {
    let memory = Memory(Mutex::new(vec![0; 0x100]));
    let mut executor = Executor::new().expect("executor");
    let store = operation(0x50, &[1 << 20, 0x1000, 0, 0x40, 0, 4]);
    executor
        .run(&store, &memory, &mut NoDraws::default())
        .expect("a GDS store");
    let load = operation(0x50, &[1 << 29, 0x40, 0, 0x1000, 0, 4]);
    executor
        .run(&load, &memory, &mut NoDraws::default())
        .expect("a GDS load");
    let error = executor.run(
        &operation(0x50, &[FROM_MEMORY, 0x8000, 0, 0x1000, 0, 1 << 26 | 4]),
        &memory,
        &mut NoDraws::default(),
    );
    let text = error.expect_err("stop").to_string();
    assert!(text.contains("out of register space at 0x8000"), "{text}");
}

/// An end-of-pipe fence can sample the GPU's core clock: eight bytes that are not zero.
#[test]
fn an_end_of_pipe_fence_samples_the_core_clock() {
    let memory = Memory(Mutex::new(vec![0; 0x100]));
    let mut executor = Executor::new().expect("executor");
    let packet = operation(0x47, &[0x504, 0x1010, 4 << 29, 0, 0]);
    executor
        .run(&packet, &memory, &mut NoDraws::default())
        .expect("run");
    let sampled = memory.bytes(0x1010, 8);
    assert!(sampled.iter().any(|byte| *byte != 0), "{sampled:?}");
    assert!(
        executor.take_events().is_empty(),
        "no interrupt was asked for"
    );
}
