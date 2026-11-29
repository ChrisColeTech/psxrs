//! Synthetic inner-image fixtures (docs/00 §5): the block walk over file boundaries, run bases
//! and sparse regions; the tail-superblock search against the mount size; and the flat 0x10
//! inode table parse with its mode refusals.

use psxrs_package::constants::naps;
use psxrs_package::constants::pfs;
use psxrs_package::formats::inner::{blocks, tree};
use psxrs_package::formats::naps::Layout;
use psxrs_package::model::error::Reason;
use psxrs_package::model::naps::{Cblock, FileOffset};

fn layout(offsets: Vec<(u64, u8)>) -> Layout {
    Layout {
        counts: psxrs_package::model::naps::Counts {
            files: offsets.len() as u32,
            compression_type: 2,
            keys: 1,
            shuffle: 0,
            ublocks: 0,
            outer_blocks: 0,
            cblock_infos: 0,
        },
        file_offsets: offsets
            .into_iter()
            .map(|(offset, kind)| FileOffset { offset, kind })
            .collect(),
        candidates: Vec::new(),
    }
}

fn data(offset_mod: u32) -> Cblock {
    Cblock {
        offset_mod,
        ..Cblock::default()
    }
}

#[test]
fn blocks_follow_boundaries_and_run_bases() {
    // A 0x50000-byte file then a 0x10000-byte one; a run base moves the second file to 256 KiB
    // block 6, 0x100 bytes in.
    let offsets = vec![(0, 0u8), (0x50000, 0u8), (0x60000, naps::KIND_MOUNT)];
    let run = Cblock {
        is_run_base: true,
        offset_mod: 0x10000,
        start_256k: 12,
        ..Cblock::default()
    };
    let records = vec![data(0), data(0), run, data(0x100), data(0x10100)];
    let (list, stats) =
        blocks::walk_blocks("t.bin", &layout(offsets), &records, 0x60000).expect("walks");
    let summary: Vec<_> = list
        .iter()
        .map(|b| (b.logical, b.on_disk, b.comp, b.uncomp))
        .collect();
    assert_eq!(
        summary,
        [
            (0, 0, 0x40000, 0x40000),
            (0x40000, 0x40000, 0x10000, 0x10000),
            (0x50000, 6 * 0x40000 + 0x100, 0x10000, 0x10000),
        ],
        "a run base holds the 256 KiB block index doubled"
    );
    assert_eq!(
        (stats.stored, stats.kraken, stats.sparse),
        (3, 0, 0),
        "every stored block's comp equals its uncomp; the terminal mount entry is the size"
    );
}

#[test]
fn a_mount_entry_inside_the_image_opens_a_sparse_region() {
    let offsets = vec![
        (0, 0u8),
        (0x10000, naps::KIND_MOUNT),
        (0x50000, 0u8),
        (0x60000, naps::KIND_MOUNT),
    ];
    let records = vec![data(0), data(0x10000), data(0x20000), data(0x20000)];
    let (list, stats) =
        blocks::walk_blocks("t.bin", &layout(offsets), &records, 0x60000).expect("walks");
    assert_eq!(list[1].comp, 0, "the sparse block has no stored bytes");
    assert_eq!(list[1].logical, 0x10000);
    assert_eq!(list[1].uncomp, 0x40000);
    assert_eq!(stats.sparse, 1);
}

#[test]
fn a_walk_that_misses_the_mount_is_refused() {
    let offsets = vec![(0x80000, naps::KIND_MOUNT)];
    let records = vec![data(0), data(0)];
    let error =
        blocks::walk_blocks("t.bin", &layout(offsets), &records, 0x80000).expect_err("short walk");
    assert_eq!(error.field, "block coverage");
}

fn superblock_bytes(mount_blocks: u64) -> Vec<u8> {
    let mut b = vec![0u8; 0x40];
    b[0..8].copy_from_slice(&2u64.to_le_bytes());
    b[8..16].copy_from_slice(&pfs::SUPERBLOCK_MAGIC.to_le_bytes());
    b[0x20..0x24].copy_from_slice(&0x10000u32.to_le_bytes());
    b[0x30..0x38].copy_from_slice(&5u64.to_le_bytes());
    b[0x38..0x40].copy_from_slice(&mount_blocks.to_le_bytes());
    b
}

#[test]
fn the_tail_superblock_must_cover_the_mount_exactly() {
    let buf = superblock_bytes(10);
    assert_eq!(tree::find_superblock(&buf, 0xA0000), Some(0));
    assert_eq!(tree::find_superblock(&buf, 0x200000), None, "wrong mount");
    let mut beyond = vec![0u8; 0x10000];
    beyond.extend_from_slice(&superblock_bytes(10));
    assert_eq!(
        tree::find_superblock(&beyond, 0xA0000),
        Some(0x10000),
        "the search steps in 0x10000 increments"
    );
    assert_eq!(tree::find_superblock(&[0u8; 0x40], 0xA0000), None);
}

fn inner_tree_bytes(mode: u16) -> Vec<u8> {
    // One 0x10000 superblock block, then one inode-table block with two 0xA8 inodes.
    let mut tail = vec![0u8; 0x20000];
    let sb = superblock_bytes(10);
    tail[0x38..0x40].copy_from_slice(&10u64.to_le_bytes());
    let mut sb_full = vec![0u8; 0x10000];
    sb_full[..sb.len()].copy_from_slice(&sb);
    tail[0x1C..0x1E].copy_from_slice(&mode.to_le_bytes());
    sb_full[0x1C..0x1E].copy_from_slice(&mode.to_le_bytes());
    tail[..0x10000].copy_from_slice(&sb_full);
    let mut inodes = vec![0u8; 0x10000];
    let mut write_inode = |index: usize, mode: u16, size: u64, logical: u64| {
        let at = index * pfs::INNER_INODE_SIZE as usize;
        inodes[at..at + 2].copy_from_slice(&mode.to_le_bytes());
        inodes[at + 8..at + 16].copy_from_slice(&size.to_le_bytes());
        inodes[at + 0x60..at + 0x68].copy_from_slice(&logical.to_le_bytes());
    };
    write_inode(0, 0x41ED, 0x20, 0x20000); // uroot directory
    write_inode(1, 0x81A4, 0x1234, 0); // a file at logical 0
    tail[0x10000..0x20000].copy_from_slice(&inodes);
    tail
}

#[test]
fn the_flat_inode_table_parses_in_flat_mode() {
    let tail = inner_tree_bytes(0x10);
    let inner = tree::parse_tree("t.bin", &tail, 0, 0).expect("parses");
    assert_eq!(inner.block_size, 0x10000);
    assert_eq!(inner.inodes.len(), 5, "the superblock's inode count stands");
    assert!(inner.inodes[0].is_dir());
    assert_eq!(inner.inodes[1].size, 0x1234);
    assert_eq!(inner.inodes[1].logical, 0);
}

#[test]
fn inner_modes_other_than_flat_are_refused_by_name() {
    // 0x410 passes the rule (0x410 & 0x13 == 0x10), like the flat mode itself.
    for mode in [0x12u16, 0x11, 0x13, 0x00, 0x411] {
        let tail = inner_tree_bytes(mode);
        let error = tree::parse_tree("t.bin", &tail, 0, 0).expect_err("mode");
        let Reason::UnsupportedFeature(what) = error.reason else {
            panic!("expected a named refusal, got {error}");
        };
        assert!(
            what.contains(&format!("{mode:#x}")),
            "names the mode: {what}"
        );
    }
}
