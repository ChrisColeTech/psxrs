//! Synthetic FIH, CNT, outer PFS, NAPS and inner tree through the complete PKG5 pipeline.

use std::io::Write;
use std::path::PathBuf;

use psxrs_package::constants::{fih, magic, naps, pfs};
use psxrs_package::services::{Pkg5, Pkg5Vfs};

mod pkg5_support;
use pkg5_support::*;

const PFS_OFFSET: u64 = 0x10000;
const BLOCK: u64 = 0x10000;
const MOUNT: u64 = 0x70000;
const HELLO_SIZE: u64 = 0x30000;
const IMAGE_BLOCKS: u64 = 7;

fn build_package() -> Vec<u8> {
    let mut image = vec![0u8; MOUNT as usize];
    for (index, byte) in image.iter_mut().enumerate().take(HELLO_SIZE as usize) {
        *byte = (index % 251) as u8;
    }
    let tail = HELLO_SIZE as usize;
    // Inner superblock: version 2, magic, mode flat 0x10, block size, 3 inodes, mount/size.
    let mut superblock = vec![0u8; BLOCK as usize];
    let edits = [
        u64_le(0x00, 2),
        u64_le(0x08, pfs::SUPERBLOCK_MAGIC),
        u16_le(0x1C, pfs::INNER_MODE_FLAT),
        u32_le(0x20, BLOCK as u32),
        u64_le(0x30, 3),
        u64_le(0x38, MOUNT / BLOCK),
    ];
    for edit in edits {
        edit(&mut superblock);
    }
    image[tail..tail + BLOCK as usize].copy_from_slice(&superblock);
    // Flat inode table in the next block: uroot dir, hello.txt, root dir.
    let mut inodes = vec![0u8; BLOCK as usize];
    let mut write_inode = |index: usize, mode: u16, size: u64, logical: u64| {
        let at = index * pfs::INNER_INODE_SIZE as usize;
        inodes[at..at + 2].copy_from_slice(&mode.to_le_bytes());
        inodes[at + 8..at + 16].copy_from_slice(&size.to_le_bytes());
        inodes[at + pfs::INNER_INODE_OFFSET_LOGICAL as usize
            ..at + pfs::INNER_INODE_OFFSET_LOGICAL as usize + 8]
            .copy_from_slice(&logical.to_le_bytes());
    };
    write_inode(0, 0x41ED, 0x20, HELLO_SIZE + 3 * BLOCK); // the image root
    write_inode(1, 0x41ED, 0x20, HELLO_SIZE + 2 * BLOCK); // uroot
    write_inode(2, 0x81A4, HELLO_SIZE, 0); // hello.txt
    image[tail + BLOCK as usize..tail + 2 * BLOCK as usize].copy_from_slice(&inodes);
    // Directory records: the image root names uroot; uroot holds hello.txt.
    let dirent = |ino: u32, kind: u32, name: &str| {
        let mut r = vec![0u8; 16 + name.len()];
        r[0..4].copy_from_slice(&ino.to_le_bytes());
        r[4..8].copy_from_slice(&kind.to_le_bytes());
        r[8..12].copy_from_slice(&(name.len() as u32).to_le_bytes());
        r[12..16].copy_from_slice(&((16 + name.len()) as u32).to_le_bytes());
        r[16..].copy_from_slice(name.as_bytes());
        r
    };
    let uroot_dir = dirent(2, pfs::DIRENT_KIND_FILE, "hello.txt");
    image[tail + 2 * BLOCK as usize..tail + 2 * BLOCK as usize + uroot_dir.len()]
        .copy_from_slice(&uroot_dir);
    let root_dir = dirent(1, pfs::DIRENT_KIND_DIR, "uroot");
    image[tail + 3 * BLOCK as usize..tail + 3 * BLOCK as usize + root_dir.len()]
        .copy_from_slice(&root_dir);

    // --- NAPS layout: two stored blocks, three file offsets, three CblockInfo rows. The
    // digest table is 16 + outer_blocks * 8 bytes, so the offsets sit at 72 and the rows at
    // 104 for this geometry. ---
    let mut naps_blob = vec![0u8; 131usize];
    let w0 = 2u64 | (2 << 24) | (2 << 32); // 3 files, compression 2, 2 ublocks
    let w1 = (MOUNT / naps::OUTER_BLOCK_SIZE) | (1 << 24); // outer blocks, 3 CblockInfo rows
    naps_blob[0..8].copy_from_slice(&w0.to_le_bytes());
    naps_blob[8..16].copy_from_slice(&w1.to_le_bytes());
    write_file_offset(&mut naps_blob, 72, 0, 0);
    write_file_offset(&mut naps_blob, 78, HELLO_SIZE, 0);
    write_file_offset(&mut naps_blob, 84, MOUNT, naps::KIND_MOUNT);
    let data_record = |offset_mod: u32, clen: u32| {
        let lo = u64::from(offset_mod) | (u64::from(clen) << 38);
        let mut raw = [0u8; naps::CBLOCK_STRIDE];
        raw[0..8].copy_from_slice(&lo.to_le_bytes());
        raw
    };
    for (index, raw) in [
        data_record(0, HELLO_SIZE as u32 - 1),
        data_record(HELLO_SIZE as u32, (MOUNT - HELLO_SIZE) as u32 - 1),
        data_record(HELLO_SIZE as u32, 0),
    ]
    .into_iter()
    .enumerate()
    {
        naps_blob[104 + index * 9..104 + (index + 1) * 9].copy_from_slice(&raw);
    }

    let param = param_json().into_bytes();
    let pfs_blocks_total = 3 + IMAGE_BLOCKS + 1; // superblock, inode table, dirents, image, naps
    let cnt_offset = PFS_OFFSET + pfs_blocks_total * BLOCK;
    let mut pkg = vec![0u8; (cnt_offset + 0x200 + param.len() as u64) as usize];
    let fih_edits = [
        u32_le(0, u32::from_le_bytes(magic::FIH_MAGIC)),
        u16_le(fih::OFFSET_SIGNED_BYTE as usize + 1, 3),
        u64_le(fih::OFFSET_PFS_OFFSET as usize, PFS_OFFSET),
        u64_le(fih::OFFSET_PFS_SIZE as usize, pfs_blocks_total * BLOCK),
        u64_le(fih::OFFSET_SUPERBLOCK as usize, PFS_OFFSET),
        u64_le(fih::OFFSET_CNT as usize, cnt_offset),
    ];
    for edit in fih_edits {
        edit(&mut pkg);
    }
    // Outer superblock: plain + 64-bit mode (0x2), 3 inodes, table at block 1.
    let mut outer_sb = vec![0u8; pfs::SUPERBLOCK_SIZE];
    let outer_edits = [
        u64_le(0x00, 2),
        u64_le(0x08, pfs::SUPERBLOCK_MAGIC),
        u16_le(0x1C, pfs::MODE_64BIT),
        u32_le(0x20, BLOCK as u32),
        u64_le(0x30, 3),
        u64_le(0x38, 1),
        u64_le(0x40, 1),
        u64_le(0xD8, 1),
    ];
    for edit in outer_edits {
        edit(&mut outer_sb);
    }
    pkg[PFS_OFFSET as usize..PFS_OFFSET as usize + pfs::SUPERBLOCK_SIZE].copy_from_slice(&outer_sb);
    // Outer inode table at PFS_OFFSET + BLOCK: 0x100-byte records, 8-byte pointers at 0x68.
    let mut table = vec![0u8; BLOCK as usize];
    let mut write_outer_inode =
        |index: usize, size: u64, blocks: &[u64]| -> Result<(), std::num::TryFromIntError> {
            let at = index * 0x100;
            table[at + 8..at + 16].copy_from_slice(&size.to_le_bytes());
            for (slot, block) in blocks.iter().enumerate() {
                let ptr_at = 0x68 + slot * 8;
                table[at + ptr_at..at + ptr_at + 8].copy_from_slice(&block.to_le_bytes());
            }
            Ok(())
        };
    let _ = write_outer_inode(0, BLOCK, &[2]); // root directory
    let image_outer_blocks: Vec<u64> = (3..3 + IMAGE_BLOCKS).collect();
    let _ = write_outer_inode(1, MOUNT, &image_outer_blocks); // pfs_image.dat
    let _ = write_outer_inode(2, naps_blob.len() as u64, &[3 + IMAGE_BLOCKS]);
    pkg[PFS_OFFSET as usize + BLOCK as usize..PFS_OFFSET as usize + 2 * BLOCK as usize]
        .copy_from_slice(&table);
    let dirent = |ino: u32, name: &str| {
        let mut r = vec![0u8; 16 + name.len()];
        r[0..4].copy_from_slice(&ino.to_le_bytes());
        r[4..8].copy_from_slice(&pfs::DIRENT_KIND_FILE.to_le_bytes());
        r[8..12].copy_from_slice(&(name.len() as u32).to_le_bytes());
        r[12..16].copy_from_slice(&((16 + name.len()) as u32).to_le_bytes());
        r[16..].copy_from_slice(name.as_bytes());
        r
    };
    let image_entry = dirent(1, "pfs_image.dat");
    pkg[PFS_OFFSET as usize + 2 * BLOCK as usize
        ..PFS_OFFSET as usize + 2 * BLOCK as usize + image_entry.len()]
        .copy_from_slice(&image_entry);
    let naps_entry_offset = (PFS_OFFSET + 2 * BLOCK) as usize + image_entry.len();
    let naps_entry = dirent(2, "naps_pkg_layout.dat");
    pkg[naps_entry_offset..naps_entry_offset + naps_entry.len()].copy_from_slice(&naps_entry);
    let image_at = (PFS_OFFSET + 3 * BLOCK) as usize;
    pkg[image_at..image_at + MOUNT as usize].copy_from_slice(&image);
    let naps_at = (PFS_OFFSET + (3 + IMAGE_BLOCKS) * BLOCK) as usize;
    pkg[naps_at..naps_at + naps_blob.len()].copy_from_slice(&naps_blob);
    // Embedded CNT: header 0x100, entry table at 0x100, param.json at 0x200.
    let cnt = cnt_offset as usize;
    pkg[cnt..cnt + 4].copy_from_slice(&magic::TITLE_DATA_MAGIC);
    let cnt_edits = [
        u32_be(cnt + 0x10, 1),
        u32_be(cnt + 0x18, 0x100),
        u64_be(cnt + 0x20, 0x200),
        u64_be(cnt + 0x28, param.len() as u64),
    ];
    for edit in cnt_edits {
        edit(&mut pkg);
    }
    let id = b"EP1004-PPSA38500_00-GRANDTHEFTAUTO00";
    pkg[cnt + 0x40..cnt + 0x40 + id.len()].copy_from_slice(id);
    let row = cnt + 0x100;
    let entry_edits = [
        u32_be(row, 0x2000),
        u32_be(row + 4, 0),
        u32_be(row + 8, 0),
        u32_be(row + 16, 0x200),
        u32_be(row + 20, param.len() as u32),
    ];
    for edit in entry_edits {
        edit(&mut pkg);
    }
    pkg[cnt + 0x200..cnt + 0x200 + param.len()].copy_from_slice(&param);
    pkg
}

fn write_file_offset(blob: &mut [u8], at: usize, offset: u64, kind: u8) {
    for (shift, slot) in blob[at..at + 5].iter_mut().enumerate() {
        *slot = (offset >> (8 * shift)) as u8;
    }
    blob[at + 5] = kind;
}

fn temp_package() -> std::io::Result<(PathBuf, Vec<u8>)> {
    let bytes = build_package();
    let path = std::env::temp_dir().join(format!("psxrs-pkg5-synth-{}.pkg", std::process::id()));
    let mut file = std::fs::File::create(&path)?;
    file.write_all(&bytes)?;
    Ok((path, bytes))
}

#[test]
fn the_synthetic_package_probes_lists_and_reads() {
    let (path, bytes) = temp_package().expect("the temp package writes");
    let package = Pkg5::open(&path).expect("the synthetic package opens");

    let game = package.game();
    assert_eq!(game.console, psxrs_package::Console::Ps5);
    assert_eq!(game.title_id, "PPSA38500");
    assert_eq!(game.title, "Grand Theft Auto VI");
    assert_eq!(game.version, "01.002.001");
    assert_eq!(game.content_id, "EP1004-PPSA38500_00-GRANDTHEFTAUTO00");

    let files = package.files();
    assert_eq!(files.len(), 1, "one file under uroot: {files:?}");
    assert_eq!(files[0].path, "hello.txt");
    assert_eq!(files[0].size, HELLO_SIZE);
    let hello = package.read("hello.txt").expect("hello.txt reads");
    assert_eq!(hello.len() as u64, HELLO_SIZE);
    let image_at = (PFS_OFFSET + 3 * BLOCK) as usize;
    assert_eq!(&hello[..], &bytes[image_at..image_at + HELLO_SIZE as usize]);
    let stats = package.image_stats();
    assert_eq!(
        (stats.stored, stats.kraken, stats.sparse),
        (2, 0, 0),
        "both blocks stored"
    );
    let vfs = Pkg5Vfs::open_with_workers(&path, 4).expect("VFS opens");
    assert_eq!(Pkg5Vfs::open(&path).expect("default VFS").worker_count(), 1);
    assert_eq!(vfs.list(), [vfs.stat("hello.txt").expect("stat")]);
    assert_eq!(vfs.list()[0].size, HELLO_SIZE);
    let range = vfs
        .read_range("hello.txt", BLOCK - 8, 24)
        .expect("cross-block range");
    assert_eq!(
        range,
        bytes[image_at + BLOCK as usize - 8..image_at + BLOCK as usize + 16]
    );
    assert_eq!(vfs.read_file("hello.txt").expect("whole file"), hello);
    assert!(vfs.read_range("hello.txt", HELLO_SIZE - 1, 2).is_err());
    let _ = std::fs::remove_file(&path);
}
