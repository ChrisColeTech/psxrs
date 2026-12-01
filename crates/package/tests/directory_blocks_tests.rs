//! Directories of several blocks in the inner PFS: an entry never crosses a block, so a full block
//! has no terminator, and the directory goes on in the next block its inode covers. Every bad
//! size, count and block is a named error at its offset in the decompressed tree.
#![allow(clippy::expect_used)]

use package::formats::pfs_tree::{self, Tree};
use package::model::error::{Error, Reason};

const FILE: &str = "synthetic.pkg";
const BLOCK: usize = 0x10000;
const DIRECTORY: u16 = 0x41ED;
const REGULAR: u16 = 0x81A4;

/// The tree's blocks: the superblock, the inode table, the super-root, then the root directory.
const ROOT: usize = 3;
/// The root directory's inode, and its first file's.
const ROOT_INODE: i32 = 2;
const FIRST_FILE: i32 = 3;

fn put(block: &mut [u8], at: usize, value: i32) {
    block[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// Writes one entry that takes `size` bytes, and returns where the next one starts.
fn entry(block: &mut [u8], at: usize, inode: i32, kind: i32, name: &str, size: usize) -> usize {
    put(block, at, inode);
    put(block, at + 4, kind);
    put(block, at + 8, name.len() as i32);
    put(block, at + 12, size as i32);
    block[at + 16..at + 16 + name.len()].copy_from_slice(name.as_bytes());
    at + size
}

/// A tree whose root directory has `counts.len()` blocks, with that many files in each. In every
/// block, the last entry leaves `left` bytes of the block (0: it ends exactly at its end).
fn tree(counts: &[usize], left: usize) -> Vec<Vec<u8>> {
    let files: usize = counts.iter().sum();
    let mut blocks = vec![vec![0u8; BLOCK]; ROOT + counts.len()];
    put(&mut blocks[0], 0x30, FIRST_FILE + files as i32);
    for inode in 0..FIRST_FILE as usize + files {
        let mode = if inode < FIRST_FILE as usize {
            DIRECTORY
        } else {
            REGULAR
        };
        blocks[1][inode * 0xA8..inode * 0xA8 + 2].copy_from_slice(&mode.to_le_bytes());
        put(&mut blocks[1], inode * 0xA8 + 8, inode as i32);
    }
    let root = ROOT_INODE as usize * 0xA8;
    put(&mut blocks[1], root + 8, (counts.len() * BLOCK) as i32);
    put(&mut blocks[1], root + 96, counts.len() as i32);
    put(&mut blocks[1], root + 100, ROOT as i32);
    let at = entry(&mut blocks[2], 0, 1, 2, "flat_path_table", 32);
    entry(&mut blocks[2], at, ROOT_INODE, 3, "uroot", 24);

    let mut inode = FIRST_FILE;
    for (part, &count) in counts.iter().enumerate() {
        let block = &mut blocks[ROOT + part];
        let mut at = 0;
        if part == 0 {
            at = entry(block, at, ROOT_INODE, 4, ".", 24);
            at = entry(block, at, ROOT_INODE, 5, "..", 24);
        }
        for number in 0..count {
            let last = number + 1 == count;
            let size = if last { BLOCK - left - at } else { 32 };
            at = entry(block, at, inode, 2, &format!("file{inode}"), size);
            inode += 1;
        }
    }
    blocks
}

fn walk(blocks: &[Vec<u8>]) -> Result<Tree, Error> {
    pfs_tree::walk(FILE, blocks.len() as u64, &mut |at| {
        Ok(blocks[at as usize].clone())
    })
}

fn refused(blocks: &[Vec<u8>], field: &str, offset: usize, reason: Reason) {
    let error = walk(blocks).expect_err("refused");
    assert_eq!(error.field, field);
    assert_eq!(error.offset, offset as u64, "{error}");
    assert_eq!(error.reason, reason);
}

/// The main test: full blocks with no terminator, then the last block.
#[test]
fn a_directory_goes_on_past_its_full_blocks() {
    // With 16 bytes or more left, a terminator fits; with fewer, the block's end is the end.
    for left in [0, 8, 15, 16, 24] {
        let tree = walk(&tree(&[5, 4, 3], left)).expect("walks");
        let found: Vec<(String, i64)> = tree.files.into_iter().map(|f| (f.path, f.size)).collect();
        let expected: Vec<(String, i64)> = (3..15).map(|n| (format!("file{n}"), n)).collect();
        assert_eq!(found, expected, "{left} bytes left in each block");
    }
}

#[test]
fn a_directory_whose_only_block_is_full_reads() {
    assert_eq!(walk(&tree(&[6], 0)).expect("walks").files.len(), 6);
}

#[test]
fn a_subdirectory_after_a_full_block_has_its_own_path() {
    let mut blocks = tree(&[3, 2], 0);
    // The root's last entry is a directory, and that directory's block follows the root's.
    let inode = FIRST_FILE + 4;
    let table = inode as usize * 0xA8;
    blocks[1][table..table + 2].copy_from_slice(&DIRECTORY.to_le_bytes());
    put(&mut blocks[1], table + 96, 1);
    put(&mut blocks[1], table + 100, ROOT as i32 + 2);
    put(&mut blocks[ROOT + 1], 32 + 4, 3);
    put(&mut blocks[0], 0x30, inode + 2);
    let file = (inode + 1) as usize * 0xA8;
    blocks[1][file..file + 2].copy_from_slice(&REGULAR.to_le_bytes());
    let mut block = vec![0u8; BLOCK];
    let at = entry(&mut block, 0, inode, 4, ".", 24);
    let at = entry(&mut block, at, ROOT_INODE, 5, "..", 24);
    entry(&mut block, at, inode + 1, 2, "inside", BLOCK - at);
    blocks.push(block);
    let files = walk(&blocks).expect("walks").files;
    assert_eq!(files.last().expect("a file").path, "file7/inside");
}

#[test]
fn an_entry_that_crosses_its_block_is_refused() {
    let mut blocks = tree(&[5, 4], 0);
    let last = 48 + 4 * 32; // the first block's last entry
    put(&mut blocks[ROOT], last + 12, (BLOCK - last + 8) as i32);
    let offset = ROOT * BLOCK + last;
    refused(&blocks, "dirent size", offset, Reason::FieldOutOfRange);
}

#[test]
fn bytes_that_are_not_zero_at_the_end_of_a_block_are_refused() {
    let mut blocks = tree(&[5, 4], 8);
    blocks[ROOT][BLOCK - 1] = 1;
    let offset = ROOT * BLOCK + BLOCK - 8;
    refused(&blocks, "dirent", offset, Reason::Truncated);
}

#[test]
fn bad_entry_sizes_and_name_lengths_are_refused() {
    for (field_at, value, field) in [
        (12, 0, "dirent size"),
        (12, -8, "dirent size"),
        (12, i32::MAX, "dirent size"),
        (8, 0, "dirent name"),
        (8, -1, "dirent name"),
        (8, i32::MAX, "dirent name"),
        (0, -1, "dirent ino"),
    ] {
        let mut blocks = tree(&[5, 4], 0);
        put(&mut blocks[ROOT + 1], field_at, value);
        let offset = (ROOT + 1) * BLOCK;
        refused(&blocks, field, offset, Reason::FieldOutOfRange);
    }
}

/// The inode's first block, block count and size say which blocks a directory goes on in. The
/// walk stops at the first block outside them, though no block before it has a terminator.
#[test]
fn a_block_outside_its_directory_is_refused() {
    let root = ROOT_INODE as usize * 0xA8;
    for (field_at, value) in [
        (96, 1),
        (96, 0),
        (100, 0),
        (100, 4),
        (100, -1),
        (8, BLOCK as i32),
        (8, 0),
        (12, -1), // the size's upper half: a negative size
    ] {
        let mut blocks = tree(&[5, 4], 0);
        put(&mut blocks[1], root + field_at, value);
        let offset = (ROOT + 1) * BLOCK;
        let reason = Reason::FieldOutOfRange;
        refused(&blocks, "directory block", offset, reason);
    }
}

#[test]
fn a_tree_cut_after_a_full_block_is_refused() {
    let mut blocks = tree(&[5, 4, 3], 0);
    blocks.pop();
    let end = blocks.len() * BLOCK;
    refused(&blocks, "dirent walk", end, Reason::Truncated);
}

#[test]
fn more_names_than_inodes_are_refused() {
    let mut blocks = tree(&[5, 4], 0);
    put(&mut blocks[0], 0x30, FIRST_FILE + 8);
    let offset = (ROOT + 1) * BLOCK + 3 * 32;
    refused(&blocks, "dirent count", offset, Reason::FieldOutOfRange);
}

/// The root's inode number is the count of the super-root's entries, so it needs its end.
#[test]
fn a_full_super_root_is_still_refused() {
    let mut blocks = tree(&[5], 0);
    put(&mut blocks[2], 32 + 12, (BLOCK - 32) as i32);
    let offset = 2 * BLOCK + BLOCK;
    refused(&blocks, "dirent", offset, Reason::Truncated);
}
