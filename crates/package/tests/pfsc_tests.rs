//! PFSC parsing and block decompression on synthetic images: the magic search from 0x20000, the
//! little-endian header and sector map, zlib inflate against `flate2`-compressed fixtures, and the
//! stored-block path.

use flate2::Compression;
use flate2::write::ZlibEncoder;
use psxrs_package::formats::pfsc;
use psxrs_package::model::error::Reason;
use std::io::Write;

const FILE: &str = "synthetic.pkg";
const BLOCK: usize = 0x10000;

/// A decrypted image whose PFSC header sits at `at` with `num_blocks` sector-map entries.
fn image(at: usize, num_blocks: u64, block_size: i64, data_length: i64) -> Vec<u8> {
    let mut bytes = vec![0u8; at + 0x30 + (num_blocks as usize + 1) * 8 + 16];
    bytes[at..at + 4].copy_from_slice(&psxrs_package::constants::PFSC_MAGIC);
    let put64 = |bytes: &mut [u8], at: usize, value: u64| {
        bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
    };
    put64(&mut bytes, at + 0x10, block_size as u64);
    put64(&mut bytes, at + 0x18, 0x30); // the sector map follows the header
    put64(&mut bytes, at + 0x20, 0x30 + (num_blocks + 1) * 8);
    put64(&mut bytes, at + 0x28, data_length as u64);
    for index in 0..=num_blocks {
        let at = at + 0x30 + index as usize * 8;
        put64(&mut bytes, at, index * block_size as u64);
    }
    bytes
}

#[test]
fn the_magic_is_found_at_the_first_probed_offset() {
    let mut bytes = vec![0u8; 0x20000 + 0x30];
    bytes[0x20000..0x20004].copy_from_slice(&psxrs_package::constants::PFSC_MAGIC);
    assert_eq!(pfsc::find(&bytes, FILE).expect("found"), 0x20000);
}

#[test]
fn the_search_steps_in_0x10000_increments() {
    let mut bytes = vec![0u8; 0x40000 + 0x30];
    bytes[0x30000..0x30004].copy_from_slice(&psxrs_package::constants::PFSC_MAGIC);
    assert_eq!(pfsc::find(&bytes, FILE).expect("found"), 0x30000);
}

#[test]
fn a_missing_magic_is_an_error() {
    let bytes = vec![0u8; 0x21000];
    let error = pfsc::find(&bytes, FILE).expect_err("refused");
    assert_eq!(error.reason, Reason::NotASource);
}

#[test]
fn header_and_sector_map_parse_little_endian() {
    let bytes = image(0x20000, 3, 0x10000, 0x30000);
    let (header, map) = pfsc::parse(&bytes, 0x20000, FILE).expect("parses");
    assert_eq!(header.block_size, 0x10000);
    assert_eq!(header.block_offsets, 0x30);
    assert_eq!(header.data_length, 0x30000);
    assert_eq!(map, vec![0, 0x10000, 0x20000, 0x30000]);
}

#[test]
fn a_broken_block_size_is_out_of_range() {
    let bytes = image(0x20000, 3, 0, 0x30000);
    let error = pfsc::parse(&bytes, 0x20000, FILE).expect_err("refused");
    assert_eq!(error.reason, Reason::FieldOutOfRange);
    assert_eq!(error.offset, 0x20000);
}

#[test]
fn a_sector_map_beyond_the_image_is_out_of_range() {
    // The map itself must fit the decrypted image; entry values may point beyond the cache
    // (file blocks live there), so only the map's own bounds are checked here.
    let mut bytes = image(0x20000, 4, 0x10000, 4 * 0x10000);
    bytes.truncate(0x20000 + 0x30 + 3 * 8); // the map needs five entries, the image holds three
    let error = pfsc::parse(&bytes, 0x20000, FILE).expect_err("refused");
    assert_eq!(error.field, "pfsc sector map");
}

#[test]
fn a_zlib_block_inflates_to_exactly_one_block() {
    let mut plain = vec![0u8; BLOCK];
    for (index, byte) in plain.iter_mut().enumerate() {
        *byte = (index % 251) as u8;
    }
    let stored = zlib_of(&plain).expect("compresses");
    assert!(stored.len() < BLOCK);
    let inflated = pfsc::decompress_block(&stored, FILE, 0x40).expect("inflates");
    assert_eq!(inflated.len(), BLOCK);
    assert_eq!(inflated, plain);
}

#[test]
fn a_stored_block_is_copied() {
    let plain: Vec<u8> = (0..BLOCK).map(|i| (i * 7) as u8).collect();
    let copied = pfsc::decompress_block(&plain, FILE, 0x40).expect("copies");
    assert_eq!(copied, plain);
}

#[test]
fn a_partially_inflatable_block_is_an_error() {
    let plain = vec![9u8; 16]; // inflates to far less than one block
    let stored = zlib_of(&plain).expect("compresses");
    let error = pfsc::decompress_block(&stored, FILE, 0x40).expect_err("refused");
    assert_eq!(error.reason, Reason::Truncated);
    assert_eq!(error.offset, 0x40);
}

/// Compresses with zlib the way PFSC blocks are stored; shared by the block tests above.
fn zlib_of(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    encoder.finish()
}
