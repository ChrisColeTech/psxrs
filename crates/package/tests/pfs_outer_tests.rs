//! Synthetic outer-PFS fixtures (docs/00 §5): the superblock's modes, all four inode layouts
//! (signed hashes included), block lists over direct and indirect slots, and directory records
//! with their block padding.

use psxrs_package::constants::pfs;
use psxrs_package::formats::{dir_records, pfs_blocks, pfs_outer};
use psxrs_package::model::error::Reason;
use psxrs_package::model::pfs_outer::Superblock;

fn superblock(mode: u16, seed: Option<[u8; 16]>) -> Superblock {
    Superblock {
        version: 2,
        mode,
        block_size: 0x10000,
        inode_count: 2,
        inode_blocks: 1,
        inode_table_block: 1,
        seed: seed.unwrap_or([0u8; 16]),
    }
}

fn superblock_bytes(sb: &Superblock) -> Vec<u8> {
    let mut b = vec![0u8; pfs::SUPERBLOCK_SIZE];
    b[0..8].copy_from_slice(&sb.version.to_le_bytes());
    b[8..16].copy_from_slice(&pfs::SUPERBLOCK_MAGIC.to_le_bytes());
    b[0x1C..0x1E].copy_from_slice(&sb.mode.to_le_bytes());
    b[0x20..0x24].copy_from_slice(&(sb.block_size as u32).to_le_bytes());
    b[0x30..0x38].copy_from_slice(&sb.inode_count.to_le_bytes());
    b[0x38..0x40].copy_from_slice(&sb.inode_blocks.to_le_bytes());
    b[0x40..0x48].copy_from_slice(&sb.inode_blocks.to_le_bytes());
    b[0xD8..0xE0].copy_from_slice(&sb.inode_table_block.to_le_bytes());
    b[0x370..0x380].copy_from_slice(&sb.seed);
    b
}

#[test]
fn a_superblock_round_trips_its_fields() {
    let sb = superblock(0x03, Some(pfs::PLAIN_NOAUTH_SEED));
    let parsed = pfs_outer::parse_superblock("t.bin", &superblock_bytes(&sb), 0).expect("parses");
    assert_eq!(parsed, sb);
}

#[test]
fn a_bad_magic_names_the_value_found() {
    let mut b = superblock_bytes(&superblock(0, None));
    b[8..16].copy_from_slice(&0x1234u64.to_le_bytes());
    let error = pfs_outer::parse_superblock("t.bin", &b, 0).expect_err("magic");
    assert!(matches!(
        error.reason,
        Reason::BadMagic64 { found: 0x1234, .. }
    ));
}

#[test]
fn a_plausible_block_size_is_enforced() {
    let mut b = superblock_bytes(&superblock(0, None));
    b[0x20..0x24].copy_from_slice(&3u32.to_le_bytes());
    let error = pfs_outer::parse_superblock("t.bin", &b, 0).expect_err("block size");
    assert_eq!(error.field, "block size");
}

#[test]
fn an_encrypted_superblock_needs_the_plain_noauth_seed() {
    // The parse accepts the mode; the service refuses on the seed, which the plain no-auth
    // seed satisfies. The mode bits themselves round-trip either way.
    let sb = superblock(pfs::MODE_ENCRYPTED, None);
    assert!(pfs_outer::parse_superblock("t.bin", &superblock_bytes(&sb), 0).is_ok());
    let sb = superblock(pfs::MODE_ENCRYPTED, Some(pfs::PLAIN_NOAUTH_SEED));
    let parsed = pfs_outer::parse_superblock("t.bin", &superblock_bytes(&sb), 0).expect("parses");
    assert_eq!(parsed, sb);
    assert!(sb.encrypted());
}

/// Writes one inode record at `index` for the given layout, with a size and 17 pointers.
fn inode_record(layout: &pfs_outer::InodeLayout, index: usize, size: u64, ptrs: &[u64]) -> Vec<u8> {
    let mut rec = vec![0u8; layout.record_size];
    rec[8..16].copy_from_slice(&size.to_le_bytes());
    for (slot, ptr) in ptrs.iter().enumerate() {
        let at = layout.first_ptr + slot * layout.stride + layout.hash_size;
        let end = at + if layout.ptr64 { 8 } else { 4 };
        if layout.ptr64 {
            rec[at..end].copy_from_slice(&ptr.to_le_bytes());
        } else {
            rec[at..end].copy_from_slice(&(*ptr as u32).to_le_bytes());
        }
    }
    let per_block = 0x10000 / layout.record_size;
    let mut table = vec![0u8; 0x10000 * ((index / per_block) + 1).max(1)];
    let at = (index % per_block) * layout.record_size;
    table[at..at + layout.record_size].copy_from_slice(&rec);
    table
}

#[test]
fn all_four_inode_layouts_read_their_pointers() {
    let cases: [(u16, usize, usize, bool); 4] = [
        (0x1, 0x2C8, 36, false),
        (0x3, 0x310, 40, true),
        (0x0, 0xA8, 4, false),
        (0x2, 0x100, 8, true),
    ];
    for (mode, record_size, stride, ptr64) in cases {
        let sb = superblock(mode, None);
        let layout = pfs_outer::inode_layout(&sb);
        assert_eq!(layout.record_size, record_size, "mode {mode:#x}");
        assert_eq!(layout.stride, stride, "mode {mode:#x}");
        assert_eq!(layout.ptr64, ptr64, "mode {mode:#x}");
        let mut ptrs = vec![0u64; 17];
        ptrs[0] = 0x1234;
        ptrs[12] = 0x5678;
        let table = inode_record(&layout, 0, 0x60, &ptrs);
        let inodes = pfs_outer::parse_inode_table("t.bin", &table, 0, &sb, &layout)
            .expect("inode table parses");
        assert_eq!(inodes[0].size, 0x60);
        assert_eq!(inodes[0].direct[0], 0x1234, "mode {mode:#x}");
        assert_eq!(inodes[0].indirect[0], 0x5678, "mode {mode:#x}");
    }
}

#[test]
fn a_signed_inode_puts_a_hash_before_every_pointer() {
    let sb = superblock(0x1, None);
    let layout = pfs_outer::inode_layout(&sb);
    let mut table = inode_record(&layout, 0, 0x60, &[0x11]);
    // The hash sits at 0x64; the pointer after it at 0x84. Poison the hash range and check the
    // pointer still reads from the right place.
    table[0x64..0x84].fill(0xAA);
    let inodes = pfs_outer::parse_inode_table("t.bin", &table, 0, &sb, &layout).expect("parses");
    assert_eq!(inodes[0].direct[0], 0x11);
}

#[test]
fn block_lists_walk_direct_then_indirect_slots() {
    let sb = superblock(0x2, None); // 64-bit plain: 8-byte strides
    let layout = pfs_outer::inode_layout(&sb);
    let mut ptrs = vec![0u64; 17];
    for (slot, value) in ptrs.iter_mut().enumerate().take(12) {
        *value = 100 + slot as u64;
    }
    ptrs[12] = 7; // single indirect root
    let table = inode_record(&layout, 0, 0x70000, &ptrs);
    let inodes = pfs_outer::parse_inode_table("t.bin", &table, 0, &sb, &layout).expect("parses");
    // One indirect block: pointers 0..113 as 8-byte slots; the file needs 7 blocks.
    let mut indirect = vec![0u8; 0x10000];
    for (slot, value) in [200u64, 201, 202, 203].into_iter().enumerate() {
        indirect[slot * 8..slot * 8 + 8].copy_from_slice(&value.to_le_bytes());
    }
    let mut reads = 0;
    let list = pfs_blocks::block_list("t.bin", &sb, &layout, &inodes[0], 16, &mut |block| {
        reads += 1;
        assert_eq!(block, 7, "the indirect root is read once");
        Ok(indirect.clone())
    })
    .expect("block list walks");
    assert_eq!(reads, 1);
    let expected: Vec<u64> = (0..12)
        .map(|slot| 100 + slot)
        .chain([200, 201, 202, 203])
        .collect();
    assert_eq!(list, expected, "12 direct slots then the indirect block");
}

#[test]
fn directory_records_skip_padding_and_demand_names() {
    let record = |ino: u32, kind: u32, name: &str, size: usize| -> Vec<u8> {
        let mut r = vec![0u8; size];
        r[0..4].copy_from_slice(&ino.to_le_bytes());
        r[4..8].copy_from_slice(&kind.to_le_bytes());
        r[8..12].copy_from_slice(&(name.len() as u32).to_le_bytes());
        r[12..16].copy_from_slice(&(size as u32).to_le_bytes());
        r[16..16 + name.len()].copy_from_slice(name.as_bytes());
        r
    };
    let mut buf = record(2, pfs::DIRENT_KIND_DIR, "uroot", 24);
    buf.resize(0x40, 0);
    buf.extend_from_slice(&record(3, pfs::DIRENT_KIND_FILE, "pfs_image.dat", 32));
    let records = dir_records::read_dir("t.bin", 0, &buf, 0x40).expect("parses");
    let names: Vec<Vec<u8>> = records.iter().map(|r| r.name.clone()).collect();
    assert_eq!(names, [b"uroot".to_vec(), b"pfs_image.dat".to_vec()]);
    assert_eq!(records[1].kind, pfs::DIRENT_KIND_FILE);
    let mut bad = record(3, pfs::DIRENT_KIND_FILE, "x", 24);
    bad[8..12].copy_from_slice(&30u32.to_le_bytes());
    assert!(dir_records::read_dir("t.bin", 0, &bad, 0x40).is_err());
}
