//! `sceAvPlayerInitEx` (the PS5's 0x230-byte data and the PS4's smaller form) and
//! `sceAvPlayerJumpToTime`'s checks; a real jump stops by name (no seek in the host decoder).
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod av_player_fixture;
#[allow(dead_code)]
mod support;

use std::sync::Arc;

use av_player_fixture::script::Script;
use av_player_fixture::{Fixture, INIT, OBJECT, OUT};
use os::StreamKind;

const INIT_EX: &str = "o9eWRkSL+M4";
const JUMP: &str = "XC9wM+xULz8";
const ACTIVE: &str = "UbQoYawOsfY";
const INVALID: u64 = 0x806a_0001;
const FAILED: u64 = 0x806a_0002;

/// The extended data: its size, the title's allocator (the fixture's functions), events.
fn data(size: u64, allocators: bool) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x230];
    bytes[..8].copy_from_slice(&size.to_le_bytes());
    let words = [OBJECT, 0x9001, 0x9002, 0x9003, 0x9004];
    for (index, word) in words
        .iter()
        .enumerate()
        .take(if allocators { 5 } else { 4 })
    {
        bytes[8 + index * 8..16 + index * 8].copy_from_slice(&word.to_le_bytes());
    }
    bytes[88..96].copy_from_slice(&(OBJECT + 2).to_le_bytes());
    bytes[96..104].copy_from_slice(&0x9021u64.to_le_bytes());
    bytes
}

#[test]
fn init_ex_makes_a_player_and_a_jump_is_checked() {
    let movie = b"\0\0\0\x18ftypmp42 the bytes".to_vec();
    let root = std::env::temp_dir().join(format!("psxrs-av-initex-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("folder");
    std::fs::write(root.join("movie.mp4"), &movie).expect("movie");
    let script = Arc::new(Script {
        kinds: vec![StreamKind::Video],
        pictures: 2,
        ..Script::default()
    });
    let title = Fixture::new(script, root, vec![]);
    assert_eq!(title.call(INIT_EX, vec![0, OUT]), INVALID);
    assert_eq!(title.call(INIT_EX, vec![INIT, 0]), INVALID);
    title.poke(INIT, &data(0x230, false));
    assert_eq!(
        title.call(INIT_EX, vec![INIT, OUT]),
        INVALID,
        "no texture free"
    );
    for size in [0x230, 0xb0] {
        title.poke(INIT, &data(size, true));
        title.poke(OUT, &[0; 8]);
        assert_eq!(title.call(INIT_EX, vec![INIT, OUT]), 0, "{size:#x}");
        assert_ne!(title.word(OUT), 0, "{size:#x}: the handle is written");
    }
    let player = title.word(OUT);
    assert_eq!(title.call(ACTIVE, vec![player]), 0);
    assert_eq!(title.call(JUMP, vec![0x1234, 10]), INVALID);
    assert_eq!(title.call(JUMP, vec![player, 10]), FAILED, "no movie");
    assert_eq!(title.add_source(player, "/app0/movie.mp4"), Ok(0));
    let error = title.try_call(JUMP, vec![player, 10]).expect_err("no seek");
    assert!(format!("{error:?}").contains("10 ms"), "{error:?}");
}
