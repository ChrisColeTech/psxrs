#![allow(clippy::expect_used, clippy::panic)]

//! A GTA VI compute program dispatched by the whole PS5 path: the AGC submit call, the gfx10
//! queue's `DISPATCH_DIRECT`, the translator, the dispatch's check and the device. Opt-in:
//! `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<GTA VI's folder>`; the program is read from the
//! title when the test runs. `eboot.bin@a412be0` copies one dword per thread from the buffer
//! its user words 4 to 7 describe to the one words 0 to 3 describe, both with records of 4
//! bytes, at record `group * 64 + thread`.

#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use gfx10_support::title as programs;
use title::{FREE, Title};
use words::{packet, shader};

const NAME: &str = "eboot.bin@a412be0";
const PROGRAM: u64 = 0x9000;
const SOURCE: u64 = FREE;
const COPY: u64 = FREE + 0x1_0000;
const THREADS: u32 = 1000;
const POISON: u8 = 0xcc;
/// `COMPUTE_SHADER_EN`, `FORCE_START_AT_000` and `USE_THREAD_DIMENSIONS`.
const INITIATOR: u32 = 0x29;

/// A V# of `records` records of 4 bytes at `address`, range check 0.
fn descriptor(address: u64, records: u32) -> [u32; 4] {
    [address as u32, (address >> 32) as u32 | 4 << 16, records, 0]
}

/// The program's code and its compute registers from its object, or `None` without a title.
type Program = (Vec<u32>, u32, Vec<(u32, u32)>);

fn program() -> Option<Program> {
    let found = programs::programs(&programs::folder()?);
    let named = found.into_iter().find(|named| named.name == NAME);
    let program = named.unwrap_or_else(|| panic!("no {NAME}")).program;
    let code = program.code.as_chunks::<4>().0.iter();
    let code = code.map(|word| u32::from_le_bytes(*word)).collect();
    let registers = program.shader.shader.iter();
    let registers = registers
        .map(|register| (register.index, register.value))
        .collect();
    Some((code, program.hash, registers))
}

/// Binds the program and the two V#s, then dispatches `THREADS` threads.
fn dispatch(hash: u32, registers: &[(u32, u32)], copy_records: u32) -> Vec<u32> {
    // The object's own address registers are 0: the title sets them when it binds.
    let mut packets = Vec::new();
    for &(index, value) in registers.iter().filter(|(index, _)| *index != 0x22a) {
        packets.push(shader(index, &[value]));
    }
    packets.push(shader(
        0x20c,
        &[(PROGRAM >> 8) as u32, (PROGRAM >> 40) as u32],
    ));
    packets.push(shader(0x22a, &[hash]));
    let user = [descriptor(COPY, copy_records), descriptor(SOURCE, THREADS)].concat();
    packets.push(shader(0x240, &user));
    packets.push(packet(0x15, &[THREADS, 1, 1, INITIATOR]));
    packets.concat()
}

#[test]
fn a_titles_copy_program_copies_every_record_on_the_device() {
    let (Some((code, hash, registers)), Some(title)) = (program(), Title::new()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    title.put(PROGRAM, &words::program(&code, hash));
    let source: Vec<u8> = (0..THREADS)
        // Wrapping: past index 254 the pattern's top byte overflows, which is all it needs.
        .flat_map(|index| (index.wrapping_mul(0x0101_0101) ^ 0x5a5a_0000).to_le_bytes())
        .collect();
    title.put(SOURCE, &source);
    let size = source.len();
    title.put(COPY, &vec![POISON; size + 64]);
    title
        .submit(&[dispatch(hash, &registers, THREADS)])
        .expect("the dispatch runs");
    let copied = title.get(COPY, size + 64);
    let wrong = (0..size).filter(|at| copied[*at] != source[*at]).count();
    let after = copied[size..]
        .iter()
        .filter(|byte| **byte != POISON)
        .count();
    println!("{THREADS} records: {wrong} bytes wrong, {after} bytes after them written");
    assert_eq!((wrong, after), (0, 0));
    assert_eq!(title.queue.counts().dispatches, 1);

    // One record fewer than threads: the last thread's store may be out of range, and the
    // console would drop it. The check refuses the dispatch by name, and nothing is written.
    title.put(COPY, &vec![POISON; size]);
    let error = title.submit(&[dispatch(hash, &registers, THREADS - 1)]);
    let text = error.expect_err("refused").to_string();
    println!("{text}");
    assert!(text.contains("record 999 of 999"), "{text}");
    assert!(title.get(COPY, size).iter().all(|byte| *byte == POISON));
}
