//! `libSceAvPlayer` for a title that reads its own files and has no event handler: the file
//! comes through the title's reader, and the player starts itself (docs/waves/X8.md).
#![allow(clippy::expect_used)]

mod av_player_fixture;
#[allow(dead_code)]
mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use av_player_fixture::script::Script;
use av_player_fixture::{Fixture, HEAP, NAME, OUT};
use os::StreamKind;

const INVALID: u64 = 0x806a_0001;
const FAILED: u64 = 0x806a_0002;
const INFO: &str = "d8FcbzfAdQw";
const START: &str = "ET4Gr-Uu07s";
const PAUSE: &str = "9y5v+fGN4Wk";
const RESUME: &str = "w5moABNwnRY";
const ACTIVE: &str = "UbQoYawOsfY";
const VIDEO: &str = "o3+RWnHViSg";

#[test]
fn the_titles_reader_supplies_the_file_and_a_player_without_a_handler_starts_itself() {
    let file: Vec<u8> = (0..(1 << 20) + 5).map(|at| (at % 251) as u8).collect();
    let script = Arc::new(Script {
        kinds: vec![StreamKind::Video],
        pictures: 2,
        ..Script::default()
    });
    let title = Fixture::new(script.clone(), std::env::temp_dir(), file.clone());
    let player = title.init(true, false, 5);
    title.set_clock(500);
    assert_eq!(title.add_source(player, "inside/an/archive.mp4"), Ok(0));
    let log = title.taken();
    assert_eq!(log[0], format!("open 0x7701 {NAME:#x}"));
    assert_eq!(log[1], "allocate 0x7700 0x100 0x100000", "a megabyte");
    assert_eq!(log[2..4], ["read 0x0 0x100000", "read 0x100000 0x5"]);
    assert_eq!(log[4], format!("free 0x7700 {HEAP:#x}"));
    assert_eq!(log[5], "close 0x7701 0x0");
    assert_eq!(log[6..], ["texture 0x7700 0x100 0x180"; 5], "it started");
    assert_eq!(script.opened.lock().expect("opened")[0], file);

    let picture = || title.call(VIDEO, vec![player, OUT]);
    assert_eq!(title.call(ACTIVE, vec![player]), 1);
    assert_eq!(picture(), 1, "the first picture at once");
    title.set_clock(510);
    assert_eq!(picture(), 0);
    assert_eq!(title.call(RESUME, vec![player]), FAILED, "not paused");
    assert_eq!(title.call(PAUSE, vec![player]), 0);
    assert_eq!(title.call(PAUSE, vec![player]), FAILED);
    title.set_clock(600);
    assert_eq!(picture(), 0, "paused");
    assert_eq!(title.call(RESUME, vec![player]), 0);
    assert_eq!(picture(), 0, "10 ms played");
    title.set_clock(625);
    assert_eq!(picture(), 1, "35 ms played");
    assert_eq!(title.word(OUT + 16), 33);
    assert_eq!(title.call(ACTIVE, vec![player]), 0);

    // the unpadded decoder, then a loop
    title.poke(OUT, &[0; 132]);
    title.poke(OUT + 4, &3u32.to_le_bytes());
    assert_eq!(title.call("HD1YKVU26-M", vec![player, 0]), INVALID);
    assert_eq!(title.call("HD1YKVU26-M", vec![player, OUT]), 0);
    assert_eq!(title.call("OVths0xGfho", vec![player, 1]), 0);
    title.taken();
    title.set_clock(700);
    assert_eq!(title.call(START, vec![player]), 0, "over an ended movie");
    let log = title.taken();
    assert_eq!(log.len(), 10, "five buffers back, five new");
    assert_eq!(log[5], "texture 0x7700 0x100 0x24", "6 x 4, unpadded");
    assert_eq!(title.call(INFO, vec![player, 0, OUT]), 0);
    assert_eq!([title.half(OUT + 8), title.half(OUT + 12)], [6, 4]);
    assert_eq!(picture(), 1);
    let address = title.word(OUT);
    assert_eq!(title.peek(address + 6, 2), [6, 7], "rows at its width");
    assert_eq!(title.peek(address + 24, 2), [0x80, 0x80]);
    title.set_clock(740);
    assert_eq!(picture(), 1);
    let rewinds = script.rewinds.load(Ordering::SeqCst);
    assert_eq!(rewinds, 2, "the start, then the loop");
    assert_eq!(title.call(ACTIVE, vec![player]), 1, "looping");
    assert_eq!(picture(), 1);
    assert_eq!(title.word(OUT + 16), 0, "the first picture again");
}
