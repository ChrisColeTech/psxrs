//! Positioned reads over a blocked file: ranges inside one block, across blocks, at and past the
//! end; each block fetched once for a sequential run; a short block refused by name.

#![allow(clippy::expect_used)]

use package::formats::block_range::{self, BlockCache, Blocked};
use package::model::error::{Error, Reason};

const BLOCK: u64 = 16;
const SIZE: u64 = 40;

fn file() -> Blocked<'static> {
    Blocked {
        file: "synthetic.pkg",
        field: "data.bin",
        size: SIZE,
        block_size: BLOCK,
    }
}

/// Byte `n` of the file is `n` itself; the last block is whole, as a decoded PFS block is.
fn block(index: u64) -> Vec<u8> {
    (index * BLOCK..(index + 1) * BLOCK)
        .map(|byte| byte as u8)
        .collect()
}

fn read(offset: u64, length: usize, cache: &mut BlockCache, fetched: &mut Vec<u64>) -> Vec<u8> {
    let mut out = vec![0xee; length];
    let count = block_range::read(file(), offset, &mut out, cache, &mut |index| {
        fetched.push(index);
        Ok(block(index))
    })
    .expect("reads");
    out.truncate(count);
    out
}

#[test]
fn a_range_inside_one_block_fetches_that_block_only() {
    let (mut cache, mut fetched) = (BlockCache::default(), Vec::new());
    assert_eq!(read(18, 4, &mut cache, &mut fetched), [18, 19, 20, 21]);
    assert_eq!(fetched, [1]);
}

#[test]
fn a_range_across_blocks_joins_them_in_order() {
    let (mut cache, mut fetched) = (BlockCache::default(), Vec::new());
    let bytes = read(14, 20, &mut cache, &mut fetched);
    assert_eq!(bytes, (14..34).collect::<Vec<u8>>());
    assert_eq!(fetched, [0, 1, 2]);
}

#[test]
fn the_end_of_the_file_shortens_the_read_and_past_it_reads_nothing() {
    let (mut cache, mut fetched) = (BlockCache::default(), Vec::new());
    assert_eq!(read(36, 100, &mut cache, &mut fetched), [36, 37, 38, 39]);
    assert!(read(SIZE, 8, &mut cache, &mut fetched).is_empty());
    assert!(read(SIZE + 1000, 8, &mut cache, &mut fetched).is_empty());
    assert_eq!(fetched, [2]);
}

#[test]
fn sequential_small_reads_decode_each_block_once() {
    let (mut cache, mut fetched) = (BlockCache::default(), Vec::new());
    let mut whole = Vec::new();
    for offset in (0..SIZE).step_by(4) {
        whole.extend(read(offset, 4, &mut cache, &mut fetched));
    }
    assert_eq!(whole, (0..SIZE as u8).collect::<Vec<u8>>());
    assert_eq!(fetched, [0, 1, 2]);
}

#[test]
fn a_block_shorter_than_the_file_needs_is_refused_by_name() {
    let mut out = [0u8; 8];
    let error = block_range::read(
        file(),
        20,
        &mut out,
        &mut BlockCache::default(),
        &mut |_| Ok(vec![0u8; 6]),
    )
    .expect_err("short block");
    assert_eq!(error.file, "synthetic.pkg");
    assert_eq!(error.field, "data.bin");
    assert_eq!(error.offset, 20);
    assert!(matches!(error.reason, Reason::Truncated));
}

#[test]
fn a_failed_fetch_is_returned_and_not_cached() {
    let mut cache = BlockCache::default();
    let mut out = [0u8; 4];
    let failure = Error::new("synthetic.pkg", 7, "data.bin", Reason::FieldOutOfRange);
    let error = block_range::read(file(), 0, &mut out, &mut cache, &mut |_| {
        Err(failure.clone())
    })
    .expect_err("fetch fails");
    assert_eq!(error, failure);
    let mut fetched = Vec::new();
    assert_eq!(read(0, 4, &mut cache, &mut fetched), [0, 1, 2, 3]);
    assert_eq!(fetched, [0]);
}
