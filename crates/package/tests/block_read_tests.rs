//! Reading one encrypted block of a package: only the whole 0x1000-byte sectors that hold it are
//! read, so the last block reads when the file ends with them. A file that ends sooner is a named
//! error, and never gives short or zero-filled bytes.
#![allow(clippy::expect_used)]

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use aes::cipher::{BlockEncrypt, KeyInit};
use aes::{Aes128, Block};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use package::crypto::xts::{Xts, gf_double};
use package::formats::cnt;
use package::model::error::{Error, Reason};
use package::model::pfs::PfsInode;
use package::services::pkg_read::{Source, read_block};

const BLOCK: usize = 0x10000;
const SECTOR: usize = 0x1000;
/// Where the PFS image starts in the file, and the PFSC in the image.
const IMAGE: usize = 0x2000;
const PFSC: usize = 0x3000;
const TWEAK_KEY: [u8; 16] = [7; 16];
const DATA_KEY: [u8; 16] = [9; 16];

/// XTS over whole sectors, the other way round from the reader's.
fn encrypt(image: &mut [u8]) {
    let (tweaks, data) = (
        Aes128::new(&TWEAK_KEY.into()),
        Aes128::new(&DATA_KEY.into()),
    );
    let (sectors, rest) = image.as_chunks_mut::<SECTOR>();
    assert!(rest.is_empty(), "whole sectors");
    for (number, sector) in sectors.iter_mut().enumerate() {
        let mut tweak = [0u8; 16];
        tweak[..8].copy_from_slice(&(number as u64).to_le_bytes());
        tweaks.encrypt_block((&mut tweak).into());
        for block in sector.as_chunks_mut::<16>().0 {
            block.iter_mut().zip(&tweak).for_each(|(b, t)| *b ^= t);
            data.encrypt_block(Block::from_mut_slice(block));
            block.iter_mut().zip(&tweak).for_each(|(b, t)| *b ^= t);
            gf_double(&mut tweak);
        }
    }
}

/// Bytes that do not repeat from one sector to the next.
fn plain() -> Vec<u8> {
    (0..BLOCK).map(|at| (at ^ (at >> 8) ^ 0x5A) as u8).collect()
}

fn compressed(plain: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(plain).expect("compresses");
    encoder.finish().expect("compresses")
}

/// Reads `stored` as a package's last block, `start` bytes into the PFSC. The file ends with the
/// block's last sector, less `cut` bytes.
fn read_last(name: &str, stored: &[u8], start: usize, cut: usize) -> Result<Vec<u8>, Error> {
    let mut image = vec![0xC3u8; (PFSC + start + stored.len()).next_multiple_of(SECTOR)];
    image[PFSC + start..PFSC + start + stored.len()].copy_from_slice(stored);
    encrypt(&mut image);
    let mut bytes = vec![0u8; IMAGE];
    bytes[..4].copy_from_slice(&package::constants::TITLE_DATA_MAGIC);
    bytes[0x410..0x418].copy_from_slice(&(IMAGE as u64).to_be_bytes());
    let header = cnt::parse_header(name, &bytes, IMAGE as u64).expect("parses");
    bytes.extend_from_slice(&image);
    bytes.truncate(bytes.len() - cut);

    let file = format!(
        "psxrs-block-{}-{name}-{start}-{cut}.pkg",
        std::process::id()
    );
    let path: PathBuf = std::env::temp_dir().join(file);
    std::fs::write(&path, &bytes).expect("writes");
    let mut handle = File::open(&path).expect("opens");
    let sector_map = [start as u64, (start + stored.len()) as u64];
    let source = Source {
        header: &header,
        pfsc_offset: PFSC as u64,
        sector_map: &sector_map,
        xts: &Xts::new(&TWEAK_KEY, &DATA_KEY),
    };
    let inode = PfsInode {
        mode: 0x816D,
        size: BLOCK as i64,
        blocks: 1,
        loc: 0,
    };
    let result = read_block(&mut handle, name, &source, &inode, 0, "block");
    drop(handle);
    std::fs::remove_file(&path).expect("removes");
    result
}

/// The main test: a whole block at the exact end of the file.
#[test]
fn a_block_at_the_exact_end_of_the_file_reads() {
    let read = read_last("stored", &plain(), 0, 0).expect("reads");
    assert!(read == plain());
}

#[test]
fn a_block_at_every_kind_of_alignment_reads() {
    for start in [0, 1, 15, 16, 0x7FF, 0xFF0, 0xFFF, 0x1000, 0x1234] {
        let read = read_last("aligned", &plain(), start, 0).expect("reads");
        assert!(read == plain(), "start {start:#x}");
    }
}

#[test]
fn a_short_last_block_reads_at_every_kind_of_alignment() {
    let stored = compressed(&plain());
    assert!(stored.len() < BLOCK / 2, "it is short");
    // The last of these ends the block exactly at the end of its sector, and of the file.
    let exact = SECTOR - stored.len() % SECTOR;
    for start in [0, 1, 0xFF0, 0xFFF, exact - 1, exact + 1, exact] {
        let read = read_last("short", &stored, start, 0).expect("reads");
        assert!(read == plain(), "start {start:#x}");
    }
}

/// A missing byte or sector is an error at the block's first sector, whatever its alignment.
#[test]
fn a_file_cut_inside_the_blocks_sectors_is_refused() {
    let short = compressed(&plain());
    for (name, stored) in [("cut-stored", plain()), ("cut-short", short)] {
        for start in [0, 1, 0xFFF, 0x1234] {
            for cut in [1, SECTOR - 1, SECTOR, SECTOR + 1] {
                let error = read_last(name, &stored, start, cut).expect_err("refused");
                let sector = IMAGE + PFSC + start / SECTOR * SECTOR;
                assert_eq!(error.reason, Reason::Truncated, "{start:#x} {cut:#x}");
                assert_eq!(error.offset, sector as u64);
                assert_eq!((error.file.as_str(), error.field.as_str()), (name, "block"));
            }
        }
    }
}
