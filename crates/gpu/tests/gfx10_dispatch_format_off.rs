#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's `f54c712a` (`shaders.rpf@9007833`, run p10's stop: "buffer_store_format_x: no
//! translation for this opcode"), by the whole PS5 path on the device: thread 0 stores
//! `buffer_store_format_x v0, off, s[4:7], 0` (no address register: the decoder lists none) to
//! the V# at the table's `+0x10`, then every thread stores the dwords (0x800, 0)
//! `buffer_store_dwordx2 ... idxen` at its own record of the V# at `+0`. The first V#'s format
//! is 32_FLOAT, so thread 0's 0.0 is its dword 0; the rest of that buffer is untouched.
//! Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<GTA VI's folder>`.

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

const TABLE: u64 = FREE;
const RECORDS: u64 = FREE + 0x1000;
const FORMATTED: u64 = FREE + 0x2000;
const THREADS: usize = 64;
const POISON: u8 = 0xcc;
/// Range check 1; and the 32_FLOAT format (22) of the formatted one.
const RAW_WORD: u32 = 1 << 28 | 0xfac;
const FLOAT_WORD: u32 = 1 << 28 | 22 << 12 | 0xfac;

#[test]
fn the_unaddressed_formatted_store_of_f54c712a_runs_on_the_device() {
    let (Some((code, hash, registers)), Some(title)) =
        (program("shaders.rpf@9007833"), Title::new())
    else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0xf54c_712a);
    title.put(PROGRAM, &words::program(&code, hash));
    let records = [RECORDS as u32, 8 << 16, THREADS as u32, RAW_WORD];
    let formatted = [FORMATTED as u32, 4 << 16, 16, FLOAT_WORD];
    title.put(TABLE, &bytes(&[&records[..], &formatted].concat()));
    title.put(RECORDS, &[POISON; THREADS * 8]);
    title.put(FORMATTED, &[POISON; 16 * 4]);
    let user = [0, 0, TABLE as u32, (TABLE >> 32) as u32];
    let packets = dispatch(hash, &registers, &user, [1, 1, 1]);
    let submitted = title.submit(&[packets]);
    submitted.unwrap_or_else(|error| panic!("the dispatch: {error}"));
    let found = title.get(RECORDS, THREADS * 8);
    let wrong = found
        .as_chunks::<8>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, record)| {
            let low = u32::from_le_bytes([record[0], record[1], record[2], record[3]]);
            let high = u32::from_le_bytes([record[4], record[5], record[6], record[7]]);
            (low, high) != (0x800, 0)
        });
    assert_eq!(wrong.count(), 0, "records that aren't (0x800, 0)");
    let stored = title.get(FORMATTED, 16 * 4);
    let first = u32::from_le_bytes([stored[0], stored[1], stored[2], stored[3]]);
    println!("formatted dword 0: {first:08x}");
    assert_eq!(first, 0, "thread 0's 0.0");
    assert!(
        stored[4..].iter().all(|byte| *byte == POISON),
        "the store touched more than its record"
    );
}
