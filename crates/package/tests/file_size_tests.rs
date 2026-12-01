//! A file's size against its blocks: an empty file has one block and reads as no bytes, and a size
//! that needs fewer or more blocks than the inode has, or blocks past the sector map, is refused.
#![allow(clippy::expect_used)]

use package::crypto::xts::Xts;
use package::formats::cnt;
use package::model::error::Reason;
use package::model::pfs::PfsInode;
use package::services::pkg_read::{Source, check, read_file};

const FILE: &str = "synthetic.pkg";
const BLOCK: i64 = 0x10000;

/// Runs `test` with a package of three blocks (a sector map of four positions).
fn with_source(test: impl FnOnce(&Source<'_>)) {
    let mut bytes = vec![0u8; 0x440];
    bytes[..4].copy_from_slice(&package::constants::TITLE_DATA_MAGIC);
    let header = cnt::parse_header(FILE, &bytes, 0x1000).expect("parses");
    let sector_map = [0, 0x10000, 0x20000, 0x30000];
    test(&Source {
        header: &header,
        pfsc_offset: 0,
        sector_map: &sector_map,
        xts: &Xts::new(&[0; 16], &[1; 16]),
    });
}

fn inode(size: i64, blocks: u32, loc: u32) -> PfsInode {
    PfsInode {
        mode: 0x816D,
        size,
        blocks,
        loc,
    }
}

#[test]
fn an_empty_file_with_one_block_reads_as_no_bytes() {
    with_source(|source| {
        let empty = inode(0, 1, 2);
        check(FILE, source, &empty, "empty").expect("valid");
        // Nothing is read from the package for it: this handle is the crate's manifest.
        let mut handle = std::fs::File::open("Cargo.toml").expect("opens");
        let bytes = read_file(&mut handle, FILE, source, &empty, "empty").expect("reads");
        assert!(bytes.is_empty());
    });
}

#[test]
fn sizes_at_the_edges_of_their_blocks_are_valid() {
    with_source(|source| {
        for (size, blocks) in [(1, 1), (BLOCK, 1), (BLOCK + 1, 2), (3 * BLOCK, 3)] {
            check(FILE, source, &inode(size, blocks, 0), "file").expect("valid");
        }
    });
}

#[test]
fn sizes_that_do_not_match_their_blocks_are_refused() {
    with_source(|source| {
        for (size, blocks, loc) in [
            (0, 0, 0),
            (1, 0, 0),
            (BLOCK, 0, 0),
            (0, 2, 0),
            (-1, 1, 0),
            (i64::MIN, 1, 0),
            (i64::MAX, 1, 0),
            (BLOCK, 2, 0),
            (BLOCK + 1, 1, 0),
            (0, 1, 3),
            (1, 1, u32::MAX),
            (1, u32::MAX, 0),
        ] {
            let error =
                check(FILE, source, &inode(size, blocks, loc), "file").expect_err("refused");
            assert_eq!(
                error.reason,
                Reason::FieldOutOfRange,
                "{size} {blocks} {loc}"
            );
            assert_eq!(error.field, "file");
        }
    });
}
