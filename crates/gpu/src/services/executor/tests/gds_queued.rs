//! A DMA packet into or out of the Global Data Share is handed to the device to make in queue
//! order, and the draws before it are not finished for it; one the device refuses is made by
//! the executor as before, after the device has ended (`Renderer::gds_write`, `gds_read`).

use std::sync::Mutex;

use os::{GuestAccess, RegistryError};

use crate::constants::opcodes::{DMA_DATA, RELEASE_MEMORY};
use crate::services::executor::QueuedWrite;
use crate::{Draw, Error, Executor, Flush, Registers, Renderer};

#[derive(Default)]
struct Memory {
    writes: Mutex<Vec<(u64, Vec<u8>)>>,
}

impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(at as u8);
        Ok(())
    }
    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.writes.lock().unwrap().push((at, bytes.to_vec()));
        Ok(())
    }
}

/// Takes queued writes when `takes`; counts what the executor asks of it.
#[derive(Default)]
struct Device {
    takes: bool,
    queued: Vec<String>,
    finishes: usize,
    live_waits: usize,
    /// Where each guest write the executor announced was to.
    written: Vec<Option<(u64, u64)>>,
    gds_writes: Vec<(u64, Vec<u8>)>,
    gds_reads: Vec<(u64, usize)>,
}

impl Renderer for Device {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        Ok(())
    }
    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        self.finishes += 1;
        Ok(())
    }
    fn end_buffer(&mut self) -> Result<(), Error> {
        Ok(())
    }
    fn guest_writing(&mut self, written: Option<(u64, u64)>) -> Result<(), Error> {
        self.live_waits += 1;
        self.written.push(written);
        Ok(())
    }
    fn after_dispatches(&mut self, write: QueuedWrite) -> Result<bool, Error> {
        self.queued.push(format!("{write:?}"));
        Ok(self.takes)
    }
    fn gds_write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Error> {
        self.gds_writes.push((offset, bytes.to_vec()));
        Ok(())
    }
    fn gds_read(&mut self, offset: u64, bytes: &mut [u8]) -> Result<(), Error> {
        self.gds_reads.push((offset, bytes.len()));
        bytes.fill(0xab);
        Ok(())
    }
}

/// A DMA packet: the source and destination selects, their low words, the byte count.
fn dma(selects: (u32, u32), source: u32, target: u32, count: u32) -> Vec<u32> {
    let control = selects.0 << 29 | selects.1 << 20;
    let header = 0xc000_0000 | 5 << 16 | u32::from(DMA_DATA) << 8;
    vec![header, control, source, 0, target, 0, count]
}

fn run(words: &[u32], takes: bool) -> (Device, Memory) {
    let memory = Memory::default();
    let mut device = Device {
        takes,
        ..Device::default()
    };
    let mut executor = Executor::new().unwrap();
    executor.run(words, &memory, &mut device).unwrap();
    (device, memory)
}

#[test]
fn release_interrupt_three_stays_a_host_store_without_an_event() {
    let mut executor = Executor::new().unwrap();
    let header = 0xc000_0000 | 5 << 16 | u32::from(RELEASE_MEMORY) << 8;
    let mut device = Device {
        takes: true,
        ..Device::default()
    };
    for interrupt in 0..=3 {
        let memory = Memory::default();
        let control = 1 << 29 | interrupt << 24;
        let words = [header, 0, control, 4, 1, 0x1234, 0];
        executor.run(&words, &memory, &mut device).unwrap();
        let events = executor.take_events();
        assert_eq!(events.len(), usize::from(matches!(interrupt, 1 | 2)));
        assert_eq!(
            *memory.writes.lock().unwrap(),
            [(0x1_0000_0004, vec![0x34, 0x12, 0, 0])]
        );
        assert!(device.queued.is_empty());
    }
}

#[test]
fn a_fill_of_the_gds_the_device_takes_waits_for_nothing() {
    let (device, memory) = run(&dma((2, 1), 0, 0x404, 512), true);
    let fill = "Gds(Fill { offset: 1028, word: 0, bytes: 512 })";
    assert_eq!(device.queued, [fill]);
    assert_eq!((device.finishes, device.live_waits), (0, 0));
    assert!(device.gds_writes.is_empty() && device.gds_reads.is_empty());
    assert!(memory.writes.lock().unwrap().is_empty());
}

#[test]
fn a_copy_out_of_the_gds_the_device_takes_is_not_read_back_or_written_by_the_host() {
    let (device, memory) = run(&dma((1, 0), 0x404, 0x40, 4), true);
    let out = "Gds(Out { offset: 1028, target: 64, bytes: 4 })";
    assert_eq!(device.queued, [out]);
    // It writes guest memory: a draw that reads it live goes first, and nothing else waits.
    assert_eq!((device.finishes, device.live_waits), (0, 1));
    // The renderer is told where: only a draw that reads those bytes as it runs goes first.
    assert_eq!(device.written, [Some((0x40, 4))]);
    assert!(device.gds_reads.is_empty());
    assert!(memory.writes.lock().unwrap().is_empty());
}

/// A packet's own write of guest memory names its range too (`live_reads.rs`).
#[test]
fn a_data_write_tells_the_renderer_where_it_writes() {
    let header = 0xc000_0000 | 3 << 16 | 0x37 << 8;
    let (device, memory) = run(&[header, 5 << 8, 0x9000, 0, 7], false);
    assert!(!device.written.is_empty(), "the write was announced");
    assert!(device.written.iter().all(|at| *at == Some((0x9000, 4))));
    assert_eq!(*memory.writes.lock().unwrap(), [(0x9000, vec![7, 0, 0, 0])]);
}

#[test]
fn a_copy_into_the_gds_the_device_takes_reads_no_guest_memory_on_the_host() {
    let (device, _) = run(&dma((0, 1), 0x40, 0x10, 8), true);
    assert_eq!(
        device.queued,
        ["Gds(In { source: 64, offset: 16, bytes: 8 })"]
    );
    assert_eq!((device.finishes, device.live_waits), (0, 0));
    assert!(device.gds_writes.is_empty());
}

#[test]
fn a_transfer_the_device_refuses_is_made_by_the_executor_as_before() {
    let (device, memory) = run(&dma((2, 1), 7, 0x404, 8), false);
    let word = 7u32.to_le_bytes();
    assert_eq!(device.gds_writes, [(0x404, [word, word].concat())]);
    assert!(memory.writes.lock().unwrap().is_empty());
    let (device, memory) = run(&dma((1, 0), 0x404, 0x40, 4), false);
    assert_eq!(device.gds_reads, [(0x404, 4)]);
    assert_eq!(*memory.writes.lock().unwrap(), [(0x40, vec![0xab; 4])]);
}
