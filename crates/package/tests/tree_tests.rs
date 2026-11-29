//! The inner-PFS tree walk on synthetic decompressed blocks: block 0's ndinode, the inode table
//! with its zero-mode terminator, the "flat_path_table" uroot listing, then the "." / ".." dirent
//! walk that builds full paths. Stored and compressed block content arrives through the closure.

use psxrs_package::constants::limits;
use psxrs_package::formats::pfs_tree;
use psxrs_package::model::error::Reason;

const FILE: &str = "synthetic.pkg";
const BLOCK: usize = 0x10000;
const INODE: usize = 0xA8;

struct DirBlock {
    bytes: Vec<u8>,
}

impl DirBlock {
    fn new() -> Self {
        Self {
            bytes: vec![0u8; BLOCK],
        }
    }
    fn dirent(&mut self, at: usize, ino: i32, kind: i32, name: &str) -> usize {
        self.bytes[at..at + 4].copy_from_slice(&ino.to_le_bytes());
        self.bytes[at + 4..at + 8].copy_from_slice(&kind.to_le_bytes());
        self.bytes[at + 8..at + 12].copy_from_slice(&(name.len() as i32).to_le_bytes());
        // Real dirent entries are 8-byte aligned; "." (17 bytes) rounds to 24, so ".." lands at
        // 0x28 of its block, exactly where the walk looks for it.
        let entsize = (16 + name.len() + 7) & !7;
        self.bytes[at + 12..at + 16].copy_from_slice(&(entsize as i32).to_le_bytes());
        self.bytes[at + 16..at + 16 + name.len()].copy_from_slice(name.as_bytes());
        at + entsize
    }
    fn terminator(&mut self, at: usize) {
        // ino zero, spanning the rest of the block
        self.bytes[at + 12..at + 16].copy_from_slice(&((BLOCK - at) as i32).to_le_bytes());
    }
}

fn superblock_block(ndinode: u32) -> Vec<u8> {
    let mut block = vec![0u8; BLOCK];
    block[0x30..0x34].copy_from_slice(&ndinode.to_le_bytes());
    block
}

fn inode_block(records: &[(u16, i64, u32, u32)]) -> Vec<u8> {
    let mut block = vec![0u8; BLOCK];
    for (index, (mode, size, blocks, loc)) in records.iter().enumerate() {
        let at = index * INODE;
        block[at..at + 2].copy_from_slice(&mode.to_le_bytes());
        block[at + 8..at + 16].copy_from_slice(&size.to_le_bytes());
        block[at + 96..at + 100].copy_from_slice(&blocks.to_le_bytes());
        block[at + 100..at + 104].copy_from_slice(&loc.to_le_bytes());
    }
    block
}

/// Blocks for a tree with two files (`eboot.bin`, `sce_sys/param.sfo`) and one directory.
fn synthetic_blocks() -> Vec<Vec<u8>> {
    let mut uroot = DirBlock::new();
    uroot.dirent(0, 1, 4, "flat_path_table");
    let after_marker = 32; // the marker dirent is 16 + 15 bytes, aligned to 32
    uroot.dirent(after_marker, 2, 3, "uroot");
    uroot.terminator(after_marker + 24); // the uroot dirent is 16 + 5, aligned to 24

    let mut root = DirBlock::new();
    let mut at = root.dirent(0, 2, 4, ".");
    at = root.dirent(at, 1, 5, "..");
    at = root.dirent(at, 3, 2, "eboot.bin");
    at = root.dirent(at, 4, 3, "sce_sys");
    root.terminator(at);

    let mut sce_sys = DirBlock::new();
    let mut at = sce_sys.dirent(0, 4, 4, ".");
    at = sce_sys.dirent(at, 2, 5, "..");
    at = sce_sys.dirent(at, 5, 2, "param.sfo");
    sce_sys.terminator(at);

    vec![
        superblock_block(6),
        inode_block(&[
            (0x4000, 0, 0, 0),
            (0x4000, 0, 0, 0),
            (0x41ED, 0, 0, 0),
            (0x81A4, 0x40_0000, 4, 9),
            (0x41ED, 0, 0, 0),
            (0x81A4, 0x4000, 1, 13),
        ]),
        uroot.bytes,
        root.bytes,
        sce_sys.bytes,
    ]
}

fn walk(blocks: &[Vec<u8>]) -> Result<pfs_tree::Tree, psxrs_package::Error> {
    pfs_tree::walk(FILE, blocks.len() as u64, &mut move |at| {
        blocks
            .get(at as usize)
            .cloned()
            .ok_or_else(|| psxrs_package::Error::new(FILE, 0, "block", Reason::Truncated))
    })
}

#[test]
fn the_walk_names_files_with_full_paths() {
    let tree = walk(&synthetic_blocks()).expect("walks");
    let paths: Vec<&str> = tree.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["eboot.bin", "sce_sys/param.sfo"]);
    assert_eq!(tree.files[0].size, 0x40_0000);
    assert_eq!(tree.files[1].size, 0x4000);
    assert_eq!(tree.root_inode, 2);
    assert_eq!(tree.inodes[3].blocks, 4);
    assert_eq!(tree.inodes[3].loc, 9);
}

#[test]
fn a_block_of_the_wrong_size_is_an_error() {
    let mut blocks = synthetic_blocks();
    blocks[1] = vec![0u8; BLOCK - 1];
    let error = walk(&blocks).expect_err("refused");
    assert_eq!(error.reason, Reason::Truncated);
    assert_eq!(error.offset, 0x10000); // block 1 starts at one block into the image
}

#[test]
fn an_incomplete_walk_is_an_error() {
    let mut blocks = synthetic_blocks();
    // Claim more inodes than the listings name; the walk never completes.
    blocks[0][0x30..0x34].copy_from_slice(&(limits::MAX_INODE_COUNT).to_le_bytes());
    let error = walk(&blocks).expect_err("refused");
    assert_eq!(error.field, "dirent walk");
}

#[test]
fn a_missing_uroot_listing_is_an_error() {
    let mut blocks = synthetic_blocks();
    blocks[2] = vec![0u8; BLOCK]; // no flat_path_table anywhere
    let error = walk(&blocks).expect_err("refused");
    // Without the uroot scan no inode-to-path map exists, so the root listing's "." entry is
    // the first thing that cannot resolve.
    assert_eq!(error.field, "dirent parent");
}

#[test]
fn a_zero_ndinode_is_out_of_range() {
    let mut blocks = synthetic_blocks();
    blocks[0][0x30..0x34].copy_from_slice(&0u32.to_le_bytes());
    let error = walk(&blocks).expect_err("refused");
    assert_eq!(error.field, "ndinode");
}
