#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::Registry;
use support::{fixture_memory, query};

const HARDWARE_350: &str = "yb2cRhagD1I";
const CONTEXT_400: &str = "im2ZuItabu4";

fn registry() -> Registry {
    let mut registry = Registry::default();
    let kernel = os::register_kernel(&mut registry, 0x0001_2000_0000).expect("kernel");
    os::register_gnm_driver(&mut registry, &kernel).expect("gnm");
    registry
}

fn words(memory: &Arc<Mutex<Vec<u8>>>) -> Vec<u32> {
    memory
        .lock()
        .expect("memory")
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

/// Walks type-3 packets from `start` and answers the offset after the last one.
fn walk(words: &[u32], start: usize) -> usize {
    let mut at = start;
    while at < words.len() && words[at] >> 30 == 3 {
        at += 2 + (words[at] >> 16 & 0x3fff) as usize;
    }
    at
}

/// The 3.50 hardware defaults fill exactly 0x100 words: the context clear, the register runs,
/// and one filler to the end; a smaller reservation writes nothing and answers 0.
#[test]
fn hardware_defaults_fill_the_reservation() {
    let registry = registry();
    let memory = fixture_memory(0x104 * 4);
    memory.lock().expect("memory").fill(0xee);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    assert_eq!(gnm(HARDWARE_350, vec![0x1000, 0xff]), 0);
    assert!(words(&memory).iter().all(|word| *word == 0xeeee_eeee));
    assert_eq!(gnm(HARDWARE_350, vec![0x1000, 0xfffff]), 0x100);
    let words = words(&memory);
    assert_eq!(words[..3], [0xc001_2800, 0x8000_0000, 0x8000_0000]);
    assert_eq!(words[3..5], [0xc000_1200, 0], "clear state");
    assert_eq!(words[12..15], [0xc001_7600, 0x216, 0xffff_ffff]);
    assert_eq!(
        words[0x85..0x88],
        [0xc001_6900, 0x2aa, 0xff],
        "the last run"
    );
    assert_eq!(words[0x88..0x8a], [0xc076_1000, 0], "the filler");
    assert_eq!(words[0x8a], 0xeeee_eeee, "the filler's body is left alone");
    assert_eq!(walk(&words[..0x100], 0), 0x100, "packets tile it");
    assert_eq!(words[0x100], 0xeeee_eeee);
}

/// The 4.00 context defaults need exactly 0x100 words and end in a filler header.
#[test]
fn context_defaults_need_the_exact_size() {
    let registry = registry();
    let memory = fixture_memory(0x104 * 4);
    memory.lock().expect("memory").fill(0xee);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    assert_eq!(gnm(CONTEXT_400, vec![0x1000, 0x101]), 0);
    assert_eq!(gnm(CONTEXT_400, vec![0x1000, 0xff]), 0);
    assert!(words(&memory).iter().all(|word| *word == 0xeeee_eeee));
    assert_eq!(gnm(CONTEXT_400, vec![0x1000, 0x100]), 0x100);
    let words = words(&memory);
    assert_eq!(words[5..8], [0xc001_6900, 0x2f9, 0x2d]);
    assert_eq!(words[0x5d..0x60], [0xc001_6900, 0x2aa, 0xff]);
    assert_eq!(words[0x60], 0xc09e_1000, "a filler header over the rest");
    assert_eq!(words[0x61], 0xeeee_eeee);
    assert_eq!(walk(&words[..0x100], 0), 0x100);
}
