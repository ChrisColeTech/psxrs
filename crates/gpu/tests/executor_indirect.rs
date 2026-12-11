#![allow(clippy::expect_used)]

//! The draw stream's indirect buffers: a chained one stops by name, and the size ignores the
//! upper bits (the VMID, the address space and the reserved bits).

#[path = "support/constant_stream.rs"]
mod stream;

use gpu::Executor;
use stream::{Memory, Seen, draw_only, operation};

const INNER: u64 = 0x1400;

fn run(body: &[u32]) -> (Result<(), String>, usize) {
    let memory = Memory::new();
    memory.put(INNER, &draw_only());
    let mut executor = Executor::new().expect("executor");
    let mut seen = Seen::default();
    // A draw on each side: a stop runs neither the buffer nor what follows it.
    let packets = [draw_only(), operation(0x3f, body), draw_only()].concat();
    let ran = executor.run(&packets, &memory, &mut seen);
    (ran.map_err(|error| error.to_string()), seen.0.len())
}

/// An empty buffer reads nothing, so its address doesn't have to be in memory.
#[test]
fn an_empty_indirect_buffer_reads_nothing() {
    assert_eq!(run(&[0, 0, 0]), (Ok(()), 2));
}

#[test]
fn chained_indirect_buffers_stop_and_the_size_ignores_the_upper_bits() {
    let (inner, words) = (INNER as u32, draw_only().len() as u32);
    assert_eq!(run(&[inner, 0, words]), (Ok(()), 3));
    // The address space and VMID in the top byte do not matter.
    assert_eq!(run(&[inner, 0, words | 5 << 24]), (Ok(()), 3));
    // Bits 21-31 are not part of the size, so a set one changes nothing.
    for bit in 21..32 {
        assert_eq!(run(&[inner, 0, words | 1 << bit]), (Ok(()), 3), "bit {bit}");
    }
    let mut cases = vec![
        (vec![inner, 0, words | 1 << 20], "chained"),
        (vec![inner, 1 << 16, words], "reserved bits"),
        (vec![inner, 1 << 31, words], "reserved bits"),
        (vec![inner | 1, 0, words], "address"),
        (vec![inner | 2, 0, words], "address"),
        (vec![inner, 0, words, 0], "4 words"),
        (vec![inner, 0], "2 words"),
    ];
    for (body, reason) in cases.drain(..) {
        let (ran, draws) = run(&body);
        let text = ran.expect_err("a stop");
        assert!(text.contains(reason), "{body:x?}: {text}");
        assert!(text.contains(&format!("word {}", words)), "{text}");
        assert_eq!(draws, 1, "{body:x?}");
    }
}
