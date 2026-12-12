//! Draws whose reads a renderer hands to a thread of its own (`platform/lent_memory.rs`,
//! `docs/waves/FLWIN-BIND.md`): the executor waits for those reads before a packet that writes
//! guest memory, a dispatch, a label and at its run's end, and not before register writes or
//! other draws. Each draw's reads see the registers and memory of its own packet.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{GuestAccess, RegistryError};

use super::{waits_for_reads, why};
use crate::constants::opcodes::*;
use crate::constants::registers::BLEND_CONSTANTS;
use crate::model::Dispatch;
use crate::services::platform::Lender;
use crate::{Draw, Error, Executor, Flush, Registers, Renderer};

const AT: u64 = 0x9000;

/// Guest memory that notes, at every write, how many handed-off draws had not read yet.
#[derive(Default)]
struct Memory {
    bytes: Mutex<BTreeMap<u64, u8>>,
    pending: Arc<AtomicUsize>,
    pending_at_writes: Mutex<Vec<usize>>,
}

impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let held = self.bytes.lock().unwrap();
        for (offset, byte) in bytes.iter_mut().enumerate() {
            *byte = held.get(&(at + offset as u64)).copied().unwrap_or(0);
        }
        Ok(())
    }
    fn write(&self, at: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let pending = self.pending.load(Ordering::SeqCst);
        self.pending_at_writes.lock().unwrap().push(pending);
        let mut held = self.bytes.lock().unwrap();
        for (offset, byte) in bytes.iter().enumerate() {
            held.insert(at + offset as u64, *byte);
        }
        Ok(())
    }
}

/// Hands each draw's read (the word at `AT`) to a lending thread, slowly, with the register
/// value its packet set; notes how many draws had not read at each point the executor asks.
struct Binding {
    lender: Lender,
    pending: Arc<AtomicUsize>,
    /// Each draw's blend constant and the word it read, in the order the reads were made.
    seen: Arc<Mutex<Vec<(u32, u32)>>>,
    /// The draws not yet read at each dispatch, send and finish.
    pending_at: Vec<(&'static str, usize)>,
    whys: Vec<&'static str>,
    /// Whether it puts dispatches behind its draws itself (`Renderer::orders_dispatches`).
    orders: bool,
}

impl Binding {
    fn note(&mut self, what: &'static str) {
        self.pending_at
            .push((what, self.pending.load(Ordering::SeqCst)));
    }
}

impl Renderer for Binding {
    fn draw(
        &mut self,
        registers: &Registers,
        _: &Draw,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let blend = registers.get(BLEND_CONSTANTS);
        let (pending, seen) = (Arc::clone(&self.pending), Arc::clone(&self.seen));
        pending.fetch_add(1, Ordering::SeqCst);
        self.lender.lend(memory, move |memory| {
            std::thread::sleep(Duration::from_millis(5));
            let mut word = [0u8; 4];
            memory.read(AT, &mut word)?;
            seen.lock().unwrap().push((blend, u32::from_le_bytes(word)));
            pending.fetch_sub(1, Ordering::SeqCst);
            Ok(())
        })
    }
    fn dispatch(&mut self, _: &Registers, _: &Dispatch, _: &dyn GuestAccess) -> Result<(), Error> {
        self.note("dispatch");
        Ok(())
    }
    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        self.note("finish");
        Ok(())
    }
    fn send(&mut self, _: Flush) -> Result<Option<crate::services::completion::Done>, Error> {
        self.note("send");
        Ok(None)
    }
    fn orders_dispatches(&self) -> bool {
        self.orders
    }
    fn reads_done(&mut self, why: &'static str) -> Result<(), Error> {
        self.whys.push(why);
        self.lender.drain(why)
    }
}

fn packet(opcode: u8, body: &[u32]) -> Vec<u32> {
    let header = 0xc000_0000 | (body.len() as u32 - 1) << 16 | u32::from(opcode) << 8;
    [&[header][..], body].concat()
}

fn blend(value: u32) -> Vec<u32> {
    packet(SET_CONTEXT_REGISTER, &[BLEND_CONSTANTS - 0xa000, value])
}

fn draw() -> Vec<u32> {
    packet(DRAW_INDEX_AUTO, &[3, 2])
}

fn binding(memory: &Memory) -> Binding {
    Binding {
        lender: Lender::new("test-binds").unwrap(),
        pending: Arc::clone(&memory.pending),
        seen: Arc::default(),
        pending_at: Vec::new(),
        whys: Vec::new(),
        orders: false,
    }
}

/// A renderer that puts a dispatch behind its draws itself is not waited for at its packet.
#[test]
fn a_dispatch_the_renderer_orders_itself_does_not_wait_for_the_reads() {
    let memory = Memory::default();
    let mut renderer = binding(&memory);
    renderer.orders = true;
    let words = [draw(), packet(DISPATCH_DIRECT, &[1, 1, 1, 1]), draw()].concat();
    let mut executor = Executor::new().unwrap();
    executor.run(&words, &memory, &mut renderer).unwrap();
    let end = "a submission's end";
    assert_eq!(renderer.whys, [end, end]);
    assert_eq!(renderer.pending_at[0], ("dispatch", 1));
}

/// A submission's buffers share its memory: the draws of one that more follow are not waited
/// for at its end, only at the last buffer's and the submission's.
#[test]
fn a_submissions_draws_are_waited_for_at_its_last_buffer_not_at_each() {
    let memory = Memory::default();
    let mut renderer = binding(&memory);
    let mut executor = Executor::new().unwrap();
    let submission = executor.begin_submission(&memory, &renderer);
    let none = || ((0, Vec::new()), true);
    let words = [blend(3), draw(), draw()].concat();
    executor
        .run_in(&words, none(), &submission, &mut renderer)
        .unwrap();
    assert!(renderer.whys.is_empty(), "{:?}", renderer.whys);
    let last = ((0, Vec::new()), false);
    executor
        .run_in(&draw(), last, &submission, &mut renderer)
        .unwrap();
    assert_eq!(renderer.whys, ["a submission's end"]);
    assert_eq!(memory.pending.load(Ordering::SeqCst), 0);
    executor
        .end_submission(submission, &mut renderer, Ok(()))
        .unwrap();
    assert_eq!(*renderer.seen.lock().unwrap(), [(3, 0); 3]);
}

#[test]
fn writes_dispatches_labels_and_the_runs_end_wait_for_the_reads_before_them() {
    let memory = Memory::default();
    let mut renderer = binding(&memory);
    let seen = Arc::clone(&renderer.seen);
    let label = packet(EVENT_WRITE_END_OF_PIPE, &[0, 0xa000, 1 << 29, 9, 0]);
    let words = [
        blend(1),
        draw(),
        blend(2),
        draw(),
        packet(WRITE_DATA, &[5 << 8, AT as u32, 0, 7]),
        draw(),
        packet(DISPATCH_DIRECT, &[1, 1, 1, 1]),
        draw(),
        label,
        draw(),
    ]
    .concat();
    let mut executor = Executor::new().unwrap();
    executor.run(&words, &memory, &mut renderer).unwrap();
    // Each draw saw its own packet's register and the memory as its packet left it.
    let want = [(1, 0), (2, 0), (2, 7), (2, 7), (2, 7)];
    assert_eq!(*seen.lock().unwrap(), want);
    // Nothing wrote while a draw before it had yet to read, and nothing was left reading.
    let writes = memory.pending_at_writes.lock().unwrap().clone();
    assert_eq!(writes.len(), 2, "the data write and the label");
    assert!(writes.iter().all(|pending| *pending == 0), "{writes:?}");
    assert!(renderer.pending_at.iter().all(|(_, pending)| *pending == 0));
    assert_eq!(memory.pending.load(Ordering::SeqCst), 0);
    // Only the write, the dispatch, the label and the run's end waited: no register write
    // and no draw did.
    // The submission's end is asked at its last buffer and when it ends.
    let end = "a submission's end";
    let whys = ["a data write", "a dispatch", "a label", end, end];
    assert_eq!(renderer.whys, whys);
}

#[test]
fn only_packets_that_may_write_or_wait_wait_for_the_reads() {
    for opcode in [
        NOP,
        DRAW_INDEX_AUTO,
        DRAW_INDEX_2,
        INDEX_BASE,
        NUM_INSTANCES,
        SET_BASE,
    ] {
        assert!(!waits_for_reads(opcode, &[]), "{opcode:#x}");
    }
    for opcode in [
        DISPATCH_DIRECT,
        EVENT_WRITE_END_OF_PIPE,
        WAIT_REGISTER_OR_MEMORY,
    ] {
        assert!(waits_for_reads(opcode, &[]), "{opcode:#x}");
    }
    // A data write waits; a DMA into registers and an event with no dump write nothing.
    assert!(waits_for_reads(WRITE_DATA, &[5 << 8, 0x9000, 0, 7]));
    let register_dma = [0, 0, 0, 0x40, 0, 1 << 27 | 4];
    assert!(!waits_for_reads(DMA_DATA, &register_dma));
    let memory_dma = [0, 0, 0, 0x40, 0, 4];
    assert!(waits_for_reads(DMA_DATA, &memory_dma));
    assert!(!waits_for_reads(EVENT_WRITE, &[0x16, 0, 0]));
    assert_eq!(why(DISPATCH_DIRECT), "a dispatch");
    assert_eq!(why(0x7f), "another packet");
}
