#![allow(clippy::expect_used)]

//! The compute queue's memory packets (acquire, event, data write, wait) and the command
//! processor's copy (`sceAgcDcbDmaData`). The expected words are written out from the
//! references' layouts (rps5e `agc/builders.rs`, AnyPS5 `Command/src/Memory.cpp`).

mod agc_fixture;
#[allow(dead_code)]
mod support;

use agc_fixture::{PACKETS, agc};

const ACQUIRE: &str = "KT-hTp-Ch14";
const EVENT: &str = "cFazmnXpJOE";
const WRITE: &str = "eZ4+17OQz4Q";
const WAIT: &str = "htn36gPnBk4";
const DMA: &str = "WmAc2MEj6Io";

#[test]
fn a_compute_acquire_is_the_graphics_one_with_engine_zero() {
    let agc = agc(0x100, 0);
    let words = [0xc006_5800, 0, 1, 0, 0x10, 0, 4, 0xc000];
    agc.builds(ACQUIRE, &[0x4000, 0x1000, 0x100, 0x40], &words);
}

#[test]
fn compute_events_are_two_words() {
    let agc = agc(0x100, 0);
    agc.builds(EVENT, &[7, 0], &[0xc000_4600, 0x407]);
    agc.builds(EVENT, &[0x16, 0], &[0xc000_4600, 0x16]);
    agc.refuses(EVENT, &[0x40, 0], "event 0x40");
    agc.refuses(EVENT, &[0x38, 0x2000], "event 0x38");
}

#[test]
fn compute_data_writes_take_the_destination_as_it_is() {
    let agc = agc(0x100, 0);
    let data = PACKETS + 0x300;
    agc.put(data, &[1, 2]);
    let words = [0xc004_3700, 0x0010_0500, 0x2000, 0, 1, 2];
    agc.builds(WRITE, &[5, 0, 0x2000, data, 2, 0, 1], &words);
    agc.refuses(WRITE, &[0x10, 0, 0x2000, data, 2, 0, 0], "destination 16");
    agc.refuses(WRITE, &[0, 0, 0x2000, data, 2, 0, 1], "confirm 1");
    agc.refuses(WRITE, &[5, 0, 0x2000, data, 0, 0, 0], "0 words");
}

#[test]
fn compute_waits_have_notes_without_the_flag() {
    let agc = agc(0x100, 0);
    let words = [
        0xc002_7900,
        0x342,
        0xc801_0000,
        0x2000,
        0xc005_3c00,
        0x13,
        0x2000,
        0,
        5,
        0xffff_ffff,
        0x10,
        0xc001_7900,
        0x342,
        0xc800_0000,
    ];
    agc.builds(WAIT, &[0, 3, 0, 0x2000, 5, 0xffff_ffff, 0x100], &words);
    agc.refuses(WAIT, &[0, 7, 0, 0x2000, 5, 0, 0], "comparison 7");
}

#[test]
fn dma_copies_and_fills() {
    let agc = agc(0x100, 0);
    let to = 0x1_0000_2000;
    let words = [0xc005_5000, 0, 0x3000, 0, 0x2000, 1, 0x10];
    agc.builds(DMA, &[0, 0, 0, to, 0, 0, 0x3000, 0x10, 0, 0, 0], &words);
    let words = [
        0xc005_5000,
        0xc400_2001,
        0xdead_beef,
        0,
        0x2000,
        1,
        0xc000_0040,
    ];
    agc.builds(
        DMA,
        &[1, 0, 2, to, 2, 1, 0xdead_beef, 0x40, 1, 1, 1],
        &words,
    );
    let words = [0xc005_5000, 0x0030_0001, 0x30150, 0, 0x2000, 1, 0x0400_0008];
    agc.builds(DMA, &[1, 3, 0, to, 0x24, 0, 0x9999, 8, 0, 0, 0], &words);
    let words = [0xc005_5000, 0x0030_0000, 0x3017c, 0, 0x2000, 1, 0x0400_0008];
    agc.builds(DMA, &[0, 3, 0, to, 0x24, 0, 0x9999, 8, 0, 0, 0], &words);
    agc.refuses(DMA, &[0, 0, 0, to, 0, 0, 0x3000, 0x10, 2, 0, 0], "wait 2");
    agc.refuses(
        DMA,
        &[0, 0, 0, to, 0, 0, 0x3000, 1 << 26, 0, 0, 0],
        "one bit each",
    );
}
