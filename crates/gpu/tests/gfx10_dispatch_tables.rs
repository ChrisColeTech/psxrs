#![allow(clippy::expect_used, clippy::panic)]

//! A bindless table of T#s in a dispatch, by the whole PS5 path (the AGC submit call,
//! `DISPATCH_DIRECT`, the translator, the dispatch's check and the device): the table's
//! entries are bound as one array of images, an entry of zeros and the one after the table as
//! the null image (`dispatch/images.rs` `tables`, `compute_images.rs`).
//!
//! The program is `shader`'s `gfx10_dispatch_tables` one: each wave of 32 picks entry
//! `v_readfirstlane(v0)` of the table in s[4:7] (0 for the first wave of a group of 64, 32 for
//! the second), loads texel (0, 0) through it and stores it at its thread's dword of the
//! buffer in s[0:3]. `llvm-mc -mcpu=gfx1013` assembled the words. Opt-in: `PSXRS_VULKAN=1`.

#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/gfx10_images.rs"]
mod images;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use images::*;
use title::{FREE, Title};

const CODE: [u32; 14] = [
    0x7e20_0500, // v_readfirstlane_b32 s16, v0
    0x8f10_8510, // s_lshl_b32 s16, s16, 5
    0xf42c_0202, // s_buffer_load_dwordx8 s[8:15], s[4:7], s16
    0x2000_0000,
    0x7e04_0280, // v_mov_b32 v2, 0
    0x7e06_0280, // v_mov_b32 v3, 0
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xf000_0108, // image_load v1, v[2:3], s[8:15] dmask:0x1 dim:2D
    0x0002_0102,
    0x3422_0082, // v_lshlrev_b32 v17, 2, v0
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v1, v17, s[0:3], 0 offen
    0x8000_0111,
    0xbf81_0000, // s_endpgm
];
const HASH: u32 = 0x7ab1_e5e5;
/// A group of 64 threads (two waves of 32), the float mode every program has, eight user
/// words, the group's x.
const REGISTERS: [(u32, u32); 5] = [
    (0x207, 64),
    (0x208, 1),
    (0x209, 1),
    (0x212, 0x002c_0000),
    (0x213, 0x90),
];
/// A raw buffer's word 3.
const RAW: u32 = 3 << 28;
const TABLE: u64 = FREE;
const STORES: u64 = FREE + 0x1000;
const STORE_BYTES: u32 = 64 * 4;
const ENTRIES: u32 = 40;
/// Three 8 x 8 images, each a value everywhere.
const IMAGES: [(u64, f32); 3] = [
    (FREE + 0x1_0000, 1.5),
    (FREE + 0x2_0000, -7.0),
    (FREE + 0x3_0000, 2.25),
];

fn image(title: &Title, (address, value): (u64, f32)) -> [u32; 8] {
    let image = TSharp::new(address, R32_FLOAT, TYPE_2D, [8, 8, 1]);
    image.write(title, 0, &bytes(&[value.to_bits(); 64]));
    image.words()
}

/// Runs the dispatch with these images at these entries (the rest zeros), and answers what
/// each thread stored.
fn run(title: &Title, entries: &[(u32, (u64, f32))]) -> Vec<f32> {
    title.put(PROGRAM, &words::program(&CODE, HASH));
    let mut table = vec![0u32; (ENTRIES * 8) as usize];
    for &(entry, made) in entries {
        let at = (entry * 8) as usize;
        table[at..at + 8].copy_from_slice(&image(title, made));
    }
    title.put(TABLE, &bytes(&table));
    title.put(STORES, &vec![0xcc; STORE_BYTES as usize]);
    let user = [
        STORES as u32,
        0,
        STORE_BYTES,
        RAW,
        TABLE as u32,
        0,
        ENTRIES * 32,
        RAW,
    ];
    let packets = dispatch_waves(HASH, &REGISTERS, &user, [1, 1, 1], INITIATOR | WAVE32);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    floats(&title.get(STORES, STORE_BYTES as usize))
}

#[test]
fn each_wave_loads_through_its_own_entry_of_the_table() {
    let Some(title) = Title::new() else {
        return;
    };
    let [first, unused, other] = IMAGES;
    let found = run(&title, &[(0, first), (1, unused), (32, other)]);
    let (low, high) = found.split_at(32);
    assert!(low.iter().all(|it| *it == first.1), "entry 0: {low:?}");
    assert!(high.iter().all(|it| *it == other.1), "entry 32: {high:?}");
}

#[test]
fn an_entry_of_zeros_is_the_null_image() {
    let Some(title) = Title::new() else {
        return;
    };
    let [first, unused, _] = IMAGES;
    let found = run(&title, &[(0, first), (1, unused)]);
    let (low, high) = found.split_at(32);
    assert!(low.iter().all(|it| *it == first.1), "entry 0: {low:?}");
    assert!(
        high.iter().all(|it| *it == 0.0),
        "entry 32, zeros: {high:?}"
    );
}
