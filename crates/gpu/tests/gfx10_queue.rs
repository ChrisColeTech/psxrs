#![allow(clippy::expect_used)]

//! The gfx10 queue over recorded display calls: the order of effects, the state context
//! operations keep, and the report of a refused buffer, which changes nothing.

use std::sync::Mutex;

use gpu::{Gfx10Counts, Gfx10Queue};
use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};

const BASE: u64 = 0x1000;
const LABEL: u64 = 0x1800;
const TABLE: u64 = 0x1900;

/// Guest memory from `BASE`, and each display call with the label's value at that moment.
struct Title {
    memory: Mutex<Vec<u8>>,
    calls: Mutex<Vec<(String, u32)>>,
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

impl Title {
    fn new() -> Self {
        Self {
            memory: Mutex::new(vec![0; 0x1000]),
            calls: Mutex::default(),
        }
    }

    fn put(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.write(address, &bytes).expect("put");
    }

    fn label(&self) -> u32 {
        let mut bytes = [0; 4];
        self.read(LABEL, &mut bytes).expect("label");
        u32::from_le_bytes(bytes)
    }

    fn called(&self, name: String) -> Result<(), RegistryError> {
        let label = self.label();
        self.calls.lock().expect("calls").push((name, label));
        Ok(())
    }

    fn submit(&self, queue: &Gfx10Queue, packets: &[Vec<u32>]) -> Result<(), RegistryError> {
        let words = packets.concat();
        self.put(BASE, &words);
        let buffer = CommandBuffer {
            address: BASE,
            bytes: words.len() as u32 * 4,
        };
        queue.submit(buffer, self, self)
    }
}

impl AgcDisplay for Title {
    fn buffers(&self) -> Result<Vec<(usize, u64)>, RegistryError> {
        Ok(vec![(0, 0x8_8101_0000)])
    }

    fn wait_safe(&self, port: u32, buffer: u32) -> Result<(), RegistryError> {
        self.called(format!("wait {port} {buffer}"))
    }

    fn flip(&self, port: u32, buffer: u32, mode: u32, argument: i64) -> Result<(), RegistryError> {
        self.called(format!("flip {port} {buffer} {mode} {argument}"))
    }
}

fn packet(opcode: u32, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | opcode << 8;
    [&[header], body].concat()
}

fn nop(subtype: u32, body: &[u32]) -> Vec<u32> {
    let mut words = packet(0x10, body);
    words[0] |= subtype << 2;
    words
}

fn write(value: u32) -> Vec<u32> {
    packet(0x37, &[0x500, LABEL as u32, 0, value])
}

fn release(value: u32) -> Vec<u32> {
    packet(0x49, &[0x514, 0x4000_0000, LABEL as u32, 0, value, 0, 0])
}

fn flip() -> Vec<u32> {
    nop(0x17, &[1, 2, 1, 7, 0])
}

const DRAW: [u32; 2] = [3, 2];

#[test]
fn effects_happen_in_order() {
    let (title, queue) = (Title::new(), Gfx10Queue::new());
    let met = packet(0x3c, &[0x13, LABEL as u32, 0, 4, 0xf, 0]);
    let packets = [nop(6, &[1, 2, 0]), write(0x14), met, flip(), release(6)];
    title.submit(&queue, &packets).expect("submit");
    let calls = title.calls.lock().expect("calls").clone();
    let expected = [("wait 1 2", 0), ("flip 1 2 1 7", 0x14)];
    assert_eq!(calls, expected.map(|(name, label)| (name.into(), label)));
    assert_eq!(title.label(), 6, "the release is after the flip");
}

/// Only what has been done is counted. A buffer that stops at its draw has drawn nothing, and
/// hasn't finished. What came before the draw is counted, and what comes after isn't. A
/// release that writes nothing is no label.
#[test]
fn only_what_was_done_is_counted() {
    let (title, queue) = (Title::new(), Gfx10Queue::new());
    let silent = packet(0x49, &[0x514, 0, LABEL as u32, 0, 9, 0, 0]);
    let whole = [write(1), flip(), release(6), silent];
    title.submit(&queue, &whole).expect("submit");
    let stopped = [release(7), packet(0x2d, &DRAW), flip(), release(8)];
    title.submit(&queue, &stopped).expect_err("a draw");
    let counted = Gfx10Counts {
        submits: 2,
        finished: 1,
        draws: 0,
        flips: 1,
        labels: 2,
        htile_tests: 0,
        dispatches: 0,
    };
    assert_eq!(queue.counts(), counted);
}

/// An unknown packet stops the buffer by name at its word. What was before it has happened.
#[test]
fn an_unknown_packet_stops_at_its_word() {
    let (title, queue) = (Title::new(), Gfx10Queue::new());
    let packets = [write(1), nop(0x18, &[0]), flip()];
    let error = title.submit(&queue, &packets).expect_err("unknown");
    for part in ["0x1000", "word 5", "unknown NOP subtype 0x18"] {
        assert!(error.detail.contains(part), "{part}: {error}");
    }
    assert_eq!(title.label(), 1);
    assert!(title.calls.lock().expect("calls").is_empty());
}

/// Context registers are cleared, saved and restored; the shader bank, which holds the program
/// addresses, never is. A table is read when its packet runs, and an empty entry is skipped.
#[test]
fn only_the_context_is_saved_and_the_report_says_so() {
    let (title, queue) = (Title::new(), Gfx10Queue::new());
    let target = [0x318, 0x0881_0100, 0x2000_0390, 0, u32::MAX, 9, 0x8e, 0xf];
    title.put(TABLE, &target);
    let packets = [
        packet(0x9f, &[TABLE as u32, 0, 0x8000_0000, 4]),
        packet(0x69, &[0x8f, 0xf]),
        packet(0x76, &[8, 0x141_3fa5, 0]),
        nop(0x1a, &[3, 0]),
        packet(0x2d, &DRAW),
        nop(0x1a, &[2, 0]),
        packet(0x69, &[0x390, 1]),
        packet(0x2d, &DRAW),
        write(1),
        flip(),
        release(2),
    ];
    let error = title.submit(&queue, &packets).expect_err("a draw");
    let text = &error.detail;
    let refused = "a gfx10 draw with no device to draw on";
    assert!(text.contains(refused), "{text}");
    let draws: Vec<&str> = text.split("\ndraw ").skip(1).collect();
    assert_eq!(draws.len(), 2, "{text}");
    for draw in &draws {
        let inherited = "pixel program in the shader bank: 0x1413fa500";
        assert!(draw.contains(inherited), "{draw}");
    }
    assert!(!draws[0].contains("colour 0"), "cleared: {}", draws[0]);
    assert!(draws[0].contains("no settled value after the clear: 0x1 "));
    let restored = "colour 0: 0x10881010000 (not a display buffer)";
    assert!(draws[1].contains(restored), "with its high bits: {text}");
    for line in [
        "display buffer 0: 0x881010000",
        "not done: Write { address: 1800, values: [1] }",
        "not done: Flip { port: 1, buffer: 2, mode: 1, argument: 7 }",
        "not done: Release { address: 1800, value: 2, bytes: 8, clock: false }",
        "the report reached the end: 2 draws",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    // The report did nothing.
    assert_eq!(title.label(), 0);
    assert!(title.calls.lock().expect("calls").is_empty());
}

#[test]
fn the_report_says_where_an_unknown_packet_ends_it() {
    let (title, queue) = (Title::new(), Gfx10Queue::new());
    let draw = || packet(0x2d, &DRAW);
    let packets = [draw(), packet(0x77, &[0]), draw()];
    let error = title.submit(&queue, &packets).expect_err("a draw");
    let end = "the report ends at word 0x0003 of 0x0008, after 1 draws: opcode 0x77";
    assert!(error.detail.contains(end), "{error}");
}

/// The state lasts from buffer to buffer until the frame ends.
#[test]
fn a_frame_end_starts_the_state_again() {
    let (title, queue) = (Title::new(), Gfx10Queue::new());
    let (push, pop) = (nop(0x1a, &[1, 0]), nop(0x1a, &[2, 0]));
    let submit = |packet: &Vec<u32>| title.submit(&queue, std::slice::from_ref(packet));
    submit(&push).expect("push");
    let error = submit(&push).expect_err("twice");
    assert!(error.detail.contains("already saved"), "{error}");
    submit(&pop).expect("pop");
    submit(&push).expect("push again");
    queue.frame_done().expect("frame");
    let error = submit(&pop).expect_err("none saved");
    assert!(error.detail.contains("none saved"), "{error}");
}
