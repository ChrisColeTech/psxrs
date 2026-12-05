#![allow(clippy::expect_used)]

//! The gfx10 parser moving between buffers: jumps that call and return or chain and don't,
//! skips decided by memory when they run, and a rewind that holds until the title makes it
//! valid and then reads what the title wrote after the submit. The words are the builders'
//! (`crates/os/src/ps5_agc/control.rs`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpu::Gfx10Queue;
use gpu::formats::gfx10::decode;
use gpu::model::gfx10::Command;
use os::{AgcDisplay, AgcQueue, CommandBuffer, GuestAccess, RegistryError};

const BASE: u64 = 0x1000;
const LABEL: u64 = 0x1800;
const FLAG: u64 = 0x1804;
const CALLED: u64 = 0x1400;
const CHAINED: u64 = 0x1600;

/// Guest memory from `BASE`, and the label at each flip.
#[derive(Clone, Default)]
struct Title {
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
    fn new() -> Self {
        let title = Self::default();
        *title.memory.lock().expect("memory") = vec![0; 0x1000];
        title
    }

    fn put(&self, address: u64, words: &[u32]) {
        let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        self.write(address, &bytes).expect("put");
    }

    fn word(&self, address: u64) -> u32 {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes).expect("word");
        u32::from_le_bytes(bytes)
    }

    fn submit(&self, packets: &[Vec<u32>]) -> Result<(), RegistryError> {
        let words = packets.concat();
        self.put(BASE, &words);
        let buffer = CommandBuffer {
            address: BASE,
            bytes: words.len() as u32 * 4,
        };
        Gfx10Queue::new().submit(buffer, self, self)
    }

    fn flips(&self) -> Vec<u32> {
        self.flips.lock().expect("flips").clone()
    }
}

fn packet(opcode: u32, body: &[u32]) -> Vec<u32> {
    let header = 3 << 30 | (body.len() as u32 - 1) << 16 | opcode << 8;
    [&[header], body].concat()
}

fn write(value: u32) -> Vec<u32> {
    packet(0x37, &[0x500, LABEL as u32, 0, value])
}

fn flip() -> Vec<u32> {
    let mut words = packet(0x10, &[1, 2, 1, 7, 0]);
    words[0] |= 0x17 << 2;
    words
}

fn jump(target: u64, words: usize, chain: bool) -> Vec<u32> {
    let control = 0x0f20_0000 | u32::from(chain) << 20 | words as u32;
    packet(0x3f, &[target as u32, 0, control])
}

fn skip(count: u32) -> Vec<u32> {
    packet(0x22, &[FLAG as u32, 0, 0, count])
}

#[test]
fn the_packets_are_read() {
    let words = [0xc002_3f00, 0x2_0003, 1, 0x3f30_0010];
    let chained = Command::Jump {
        address: 0x1_0002_0000,
        words: 0x10,
        chain: true,
    };
    assert_eq!(decode(&words, 0), Ok((chained, 4)));
    let unknown = decode(&[0xc002_3f00, 0, 0, 0x4000_0001], 0).expect_err("bit 30");
    assert!(unknown.contains("INDIRECT_BUFFER"), "{unknown}");
    let branch = [&[0xc00c_3f00][..], &[0; 13]].concat();
    assert!(decode(&branch, 0).is_err(), "the conditional form");
    let skip = Command::Skip {
        address: FLAG,
        count: 5,
    };
    assert_eq!(
        decode(&[0xc003_2200, FLAG as u32, 0, 0, 5], 0),
        Ok((skip, 5))
    );
    let held = Command::Rewind { valid: false };
    assert_eq!(decode(&[0xc000_5900, 0x0100_0000], 0), Ok((held, 2)));
    assert!(decode(&[0xc000_5900, 1], 0).is_err());
}

/// A call returns after its packet; a chain does not, and returns where its buffer would.
#[test]
fn calls_return_and_chains_do_not() {
    let title = Title::new();
    title.put(
        CALLED,
        &[write(2), flip(), jump(CHAINED, 11, true)].concat(),
    );
    title.put(CHAINED, &[write(4), flip()].concat());
    let packets = [
        jump(CALLED, 15, false),
        write(3),
        flip(),
        jump(CHAINED, 11, true),
        write(9),
    ];
    title.submit(&packets).expect("submit");
    assert_eq!(title.flips(), [2, 4, 3, 4]);
    assert_eq!(title.word(LABEL), 4, "nothing after the chain ran");
}

/// A call from the last packet replaces its buffer, so a buffer may jump to itself there; a call
/// from anywhere else nests, and stops by name past 16 buffers.
#[test]
fn calls_nest_to_a_limit() {
    let title = Title::new();
    title.put(
        CALLED,
        &[jump(CALLED, 6, false), packet(0x10, &[0])].concat(),
    );
    let error = title
        .submit(&[jump(CALLED, 6, false)])
        .expect_err("too deep");
    for part in [
        "a call to 0x1400 16 buffers deep",
        "in the buffer at 0x1400",
    ] {
        assert!(error.detail.contains(part), "{part}: {error}");
    }
    let ended = Title::new();
    ended.put(CALLED, &write(5));
    ended
        .submit(&[write(1), jump(CALLED, 5, false)])
        .expect("tail");
    assert_eq!(ended.word(LABEL), 5);
}

/// The flag is read when the skip runs: an earlier packet of the same buffer may set it.
#[test]
fn a_skip_reads_its_word_when_it_runs() {
    let title = Title::new();
    title.submit(&[skip(5), write(1), flip()]).expect("skipped");
    let set = packet(0x37, &[0x500, FLAG as u32, 0, 1]);
    title
        .submit(&[set, skip(5), write(2), flip()])
        .expect("run");
    assert_eq!(title.flips(), [0, 2]);
    title.put(FLAG, &[0]);
    let error = title.submit(&[skip(9), flip()]).expect_err("too far");
    assert!(
        error.detail.contains("a skip of 9 words, 6 are left"),
        "{error}"
    );
}

/// The title writes packets after the rewind and makes it valid while the parser waits.
#[test]
fn a_rewind_waits_and_reads_again() {
    let title = Title::new();
    let rewind = packet(0x59, &[0]);
    let after = [write(6), flip()].concat();
    let placeholder = packet(0x10, &vec![0; after.len() - 1]);
    let late = title.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        late.put(BASE + 8, &after);
        late.put(BASE + 4, &[0x8000_0000]);
    });
    title.submit(&[rewind, placeholder]).expect("rewound");
    writer.join().expect("writer");
    assert_eq!(title.flips(), [6]);
}
