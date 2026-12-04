use super::super::submission::Describing;
use crate::{Completion, Done, Draw, Error, Executor, Flush, Registers, Renderer};
use os::{GuestAccess, RegistryError};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

struct Memory {
    bytes: Mutex<[u8; 64]>,
    writes: Mutex<Vec<(u64, Vec<u8>)>>,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            bytes: Mutex::new([0; 64]),
            writes: Mutex::new(Vec::new()),
        }
    }
}
impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.copy_from_slice(&self.bytes.lock().unwrap()[at as usize..at as usize + bytes.len()]);
        Ok(())
    }
    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.bytes.lock().unwrap()[at as usize..at as usize + bytes.len()].copy_from_slice(bytes);
        self.writes.lock().unwrap().push((at, bytes.to_vec()));
        Ok(())
    }
}
#[derive(Default)]
struct Fences {
    waits: Mutex<Vec<u64>>,
    failed: AtomicBool,
}
impl Completion for Fences {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        if self.failed.load(Ordering::SeqCst) {
            return Err(Error::Driver("injected fence failure".into()));
        }
        self.waits.lock().unwrap().push(serial);
        Ok(())
    }
}
#[derive(Default)]
struct Drawing {
    fences: Arc<Fences>,
    sent: u64,
    draws: usize,
    refuse: bool,
}
impl Renderer for Drawing {
    fn draw(&mut self, _: &Registers, _: &Draw, memory: &dyn GuestAccess) -> Result<(), Error> {
        self.draws += 1;
        // Preparation of the next draw is allowed without waiting for the earlier EOP.
        assert!(self.fences.waits.lock().unwrap().is_empty());
        let mut bytes = [0; 4];
        memory.read(48, &mut bytes).unwrap();
        if self.refuse {
            Err(Error::Unsupported("injected draw refusal".into()))
        } else {
            Ok(())
        }
    }
    fn send(&mut self, _: Flush) -> Result<Option<Done>, Error> {
        self.sent += 1;
        Ok(Some(Done::new(self.fences.clone(), self.sent)))
    }
    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        if self.fences.failed.load(Ordering::SeqCst) {
            return Err(Error::Driver("injected finish failure".into()));
        }
        Ok(())
    }
}
fn packet(opcode: u32, body: &[u32]) -> Vec<u32> {
    let mut result = vec![0xc000_0000 | ((body.len() as u32 - 1) << 16) | opcode << 8];
    result.extend(body);
    result
}
fn eop(at: u32, value: u32) -> Vec<u32> {
    packet(0x47, &[0x504, at, (1 << 29) | (2 << 24), value, 0])
}

#[test]
fn overlap_real_describing_adapter_records_next_draw_before_label_wait() {
    let memory = Memory::default();
    let mut drawing = Drawing::default();
    let words = [eop(8, 11), packet(0x2d, &[3, 2]), eop(16, 22)].concat();
    let mut executor = Executor::new().unwrap();
    executor
        .run(&words, &memory, &mut Describing(&mut drawing))
        .unwrap();
    assert_eq!(drawing.sent, 2, "wrapper must forward asynchronous send");
    assert_eq!(drawing.draws, 1);
    assert_eq!(*drawing.fences.waits.lock().unwrap(), [1, 2]);
    assert_eq!(
        *memory.writes.lock().unwrap(),
        [
            (8, 11u32.to_le_bytes().to_vec()),
            (16, 22u32.to_le_bytes().to_vec())
        ]
    );
    assert_eq!(executor.take_events().len(), 2);
}

/// An end-of-shader write is sent and put off like an end-of-pipe one: the next draw is
/// prepared without waiting, and the writes land in packet order, with no interrupt of its own.
#[test]
fn overlap_end_of_shader_write_is_put_off_in_order() {
    let memory = Memory::default();
    let mut drawing = Drawing::default();
    let eos = packet(0x48, &[0x2f, 8, 2 << 29, 5]);
    let words = [eos, packet(0x2d, &[3, 2]), eop(16, 22)].concat();
    let mut executor = Executor::new().unwrap();
    executor.run(&words, &memory, &mut drawing).unwrap();
    assert_eq!((drawing.sent, drawing.draws), (2, 1));
    let written = [
        (8, 5u32.to_le_bytes().to_vec()),
        (16, 22u32.to_le_bytes().to_vec()),
    ];
    assert_eq!(*memory.writes.lock().unwrap(), written);
    assert_eq!(executor.take_events().len(), 1);
}

#[test]
fn overlap_late_data_write_cannot_be_overwritten_by_earlier_eop() {
    let memory = Memory::default();
    let mut drawing = Drawing::default();
    let words = [eop(8, 11), eop(16, 22), packet(0x37, &[0x500, 8, 0, 33])].concat();
    Executor::new()
        .unwrap()
        .run(&words, &memory, &mut drawing)
        .unwrap();
    let writes = memory.writes.lock().unwrap();
    assert_eq!(writes[0], (8, 11u32.to_le_bytes().to_vec()));
    assert_eq!(writes[1], (8, 33u32.to_le_bytes().to_vec()));
    assert_eq!(writes[2], (16, 22u32.to_le_bytes().to_vec()));
    assert_eq!(*drawing.fences.waits.lock().unwrap(), [1, 2]);
}

#[test]
fn overlap_failed_completion_publishes_no_label_or_interrupt() {
    let memory = Memory::default();
    let mut drawing = Drawing::default();
    drawing.fences.failed.store(true, Ordering::SeqCst);
    let mut executor = Executor::new().unwrap();
    assert!(executor.run(&eop(8, 11), &memory, &mut drawing).is_err());
    assert!(memory.writes.lock().unwrap().is_empty());
    assert!(executor.take_events().is_empty());
}

#[test]
fn overlap_refusal_finishes_prior_work_without_publishing_failed_run_events() {
    let memory = Memory::default();
    let mut drawing = Drawing {
        refuse: true,
        ..Drawing::default()
    };
    let words = [eop(8, 11), packet(0x2d, &[3, 2])].concat();
    let mut executor = Executor::new().unwrap();
    assert!(executor.run(&words, &memory, &mut drawing).is_err());
    assert_eq!(*drawing.fences.waits.lock().unwrap(), [1]);
    assert_eq!(memory.writes.lock().unwrap().len(), 1);
    assert!(executor.take_events().is_empty());
}

#[test]
fn overlap_invalid_eop_is_refused_before_submission_or_write() {
    let memory = Memory::default();
    let mut drawing = Drawing::default();
    let words = packet(0x47, &[0x504, 8, (1 << 29) | (1 << 24), 11, 0]);
    assert!(
        Executor::new()
            .unwrap()
            .run(&words, &memory, &mut drawing)
            .is_err()
    );
    assert_eq!(drawing.sent, 0);
    assert!(memory.writes.lock().unwrap().is_empty());
}

#[test]
fn overlap_paired_constant_dump_and_dma_observe_deferred_labels() {
    let memory = Memory::default();
    let mut drawing = Drawing::default();
    let words = [eop(8, 11), packet(0x50, &[0, 8, 0, 16, 0, 4]), eop(24, 22)].concat();
    let constants = [packet(0x81, &[0, 33]), packet(0x83, &[0, 1, 24, 0])].concat();
    Executor::new()
        .unwrap()
        .run_pair(
            &words,
            (0x9000, constants),
            &memory,
            &mut Describing(&mut drawing),
        )
        .unwrap();
    let writes = memory.writes.lock().unwrap();
    assert_eq!(
        *writes,
        [
            (8, 11u32.to_le_bytes().to_vec()),
            (16, 11u32.to_le_bytes().to_vec()),
            (24, 22u32.to_le_bytes().to_vec()),
            (24, 33u32.to_le_bytes().to_vec())
        ]
    );
    assert_eq!(*drawing.fences.waits.lock().unwrap(), [1, 2]);
}
