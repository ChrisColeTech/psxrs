#![allow(clippy::expect_used)]

//! The command processor's copy (`DMA_DATA`) and the compute queue's wait notes, on the queue
//! with no device: the packets as the builders write them (`crates/os/src/ps5_agc/
//! transfer.rs`, `compute.rs`), copies and fills through guest memory, and the selectors not
//! modeled stopping by name.

#[path = "support/gfx10_guest.rs"]
mod guest;

use gpu::Gfx10Queue;
use gpu::formats::gfx10::decode;
use gpu::model::gfx10::{Command, DmaSource};
use guest::{Title, packet};

const FROM: u64 = 0x1a00;
const TO: u64 = 0x1b00;

fn read(words: &[u32]) -> Result<Command<'_>, String> {
    decode(words, 0).map(|(command, _)| command)
}

fn dma(control: u32, from: u64, to: u64, last: u32) -> Vec<u32> {
    let addresses = [
        from as u32,
        (from >> 32) as u32,
        to as u32,
        (to >> 32) as u32,
    ];
    let mut body = vec![control];
    body.extend(addresses);
    body.push(last);
    packet(0x50, &body)
}

#[test]
fn the_selectors_are_read() {
    let copy = Command::Dma {
        source: DmaSource::Memory(0x3000),
        destination: Some(0x1_0000_2000),
        bytes: 0x10,
    };
    let words = [0xc005_5000, 0, 0x3000, 0, 0x2000, 1, 0x10];
    assert_eq!(read(&words), Ok(copy));
    let fill = Command::Dma {
        source: DmaSource::Fill(0xdead_beef),
        destination: Some(0x1_0000_2000),
        bytes: 0x40,
    };
    let words = [
        0xc005_5000,
        0xc400_2001,
        0xdead_beef,
        0,
        0x2000,
        1,
        0xc000_0040,
    ];
    assert_eq!(read(&words), Ok(fill));
    let prefetch = Command::Dma {
        source: DmaSource::Memory(0x3000),
        destination: None,
        bytes: 8,
    };
    assert_eq!(
        read(&[0xc005_5000, 0x20_0000, 0x3000, 0, 0, 0, 8]),
        Ok(prefetch)
    );
    let register = [0xc005_5000, 0x0030_0001, 0x30150, 0, 0x2000, 1, 0x0400_0008];
    let error = read(&register).expect_err("a register source");
    assert!(error.contains("source 4"), "{error}");
    let gds = [0xc005_5000, 0x0010_0000, 0x3000, 0, 0, 0, 8];
    assert!(read(&gds).expect_err("GDS").contains("to GDS"));
    let reserved = [0xc005_5000, 0x0000_0100, 0x3000, 0, 0x2000, 0, 8];
    assert!(read(&reserved).is_err(), "a reserved control bit");
    let fill_nowhere = [0xc005_5000, 0x4020_0000, 7, 0, 0, 0, 8];
    assert!(read(&fill_nowhere).is_err(), "a prefetch of a value");
}

#[test]
fn copies_and_fills_move_guest_memory() {
    let title = Title::new();
    title.put(FROM, &[1, 2, 3, 4]);
    let copy = dma(0, FROM, TO + 4, 16);
    let fill = dma(0x4000_0000, 0xdead_beef, TO + 0x40, 8);
    let prefetch = dma(0x20_0000, FROM, 0, 16);
    title.submit(&[copy, fill, prefetch]).expect("runs");
    let copied: Vec<u32> = (0..5).map(|at| title.word(TO + at * 4)).collect();
    assert_eq!(copied, [0, 1, 2, 3, 4]);
    let filled: Vec<u32> = (0..3).map(|at| title.word(TO + 0x40 + at * 4)).collect();
    assert_eq!(filled, [0xdead_beef, 0xdead_beef, 0]);
}

/// A compute buffer runs on the same parser: its writes, waits (with unflagged notes), copies
/// and events, and a dispatch stops by name as on the graphics queue.
#[test]
fn compute_buffers_run_their_packets() {
    let (title, gpu) = (Title::new(), Gfx10Queue::new());
    let note = |words: &[u32]| {
        let mut note = packet(0x79, words);
        note[0] &= !0xff;
        note
    };
    let label = guest::LABEL as u32;
    let packets = [
        packet(0x37, &[0x500, label, 0, 9]),
        note(&[0x342, 0xc801_0000, label]),
        packet(0x3c, &[0x13, label, 0, 9, 0xffff_ffff, 0x10]),
        note(&[0x342, 0xc800_0000]),
        dma(0, guest::LABEL, TO, 4),
        packet(0x46, &[0x407]),
    ];
    title.compute(&gpu, 0x20, &packets).expect("runs");
    assert_eq!(title.word(TO), 9);
    let dispatch = packet(0x15, &[1, 1, 1, 0x41]);
    let error = title
        .compute(&gpu, 0x21, &[dispatch])
        .expect_err("no device");
    assert!(error.detail.contains("dispatch"), "{error}");
}

#[test]
fn compute_wait_notes_have_no_flag() {
    let begin = [0xc002_7900, 0x342, 0xc801_0000, 0x2000];
    assert_eq!(read(&begin), Ok(Command::Nothing));
    let flagged = [0xc002_7904, 0x342, 0xc801_0000, 0x2000];
    assert_eq!(read(&flagged), Ok(Command::Nothing));
    let other = [0xc002_7902, 0x342, 0xc801_0000, 0x2000];
    assert!(read(&other).is_err());
}
