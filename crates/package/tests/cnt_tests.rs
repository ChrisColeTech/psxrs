//! CNT parsing on synthetic bytes: the big-endian header, the 32-byte entry rows and the bounds
//! checks (docs/02 sections 2.10 and 2.12). The fixtures here are built byte by byte.

use package::constants;
use package::formats::cnt;
use package::model::error::Reason;

const FILE: &str = "synthetic.pkg";
const LEN: u64 = 0x4000;

/// A minimal big-endian header: real field positions, small counts.
fn header_bytes(entry_count: u32, table_offset: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; 0x440];
    let put32 = |bytes: &mut [u8], at: usize, value: u32| {
        bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
    };
    let put64 = |bytes: &mut [u8], at: usize, value: u64| {
        bytes[at..at + 8].copy_from_slice(&value.to_be_bytes());
    };
    bytes[0..4].copy_from_slice(&constants::TITLE_DATA_MAGIC);
    put32(&mut bytes, 0x0C, 15);
    put32(&mut bytes, 0x10, entry_count);
    put32(&mut bytes, 0x18, table_offset);
    put64(&mut bytes, 0x20, 0x2000);
    put64(&mut bytes, 0x30, 0);
    put32(&mut bytes, 0x78, 0xA000000);
    put64(&mut bytes, 0x410, 0x1000);
    put64(&mut bytes, 0x418, 0x2000);
    put64(&mut bytes, 0x430, LEN - 0x1000);
    put32(&mut bytes, 0x43C, 0x880000);
    bytes[0x40..0x64].copy_from_slice(b"UP1023-CUSA03235_00-0000000000000000");
    bytes
}

fn entry_row(id: u32, offset: u32, size: u32) -> [u8; 32] {
    let mut row = [0u8; 32];
    row[0..4].copy_from_slice(&id.to_be_bytes());
    row[4..8].copy_from_slice(&0u32.to_be_bytes());
    row[16..20].copy_from_slice(&offset.to_be_bytes());
    row[20..24].copy_from_slice(&size.to_be_bytes());
    row
}

#[test]
fn header_fields_parse_big_endian() {
    let header = cnt::parse_header(FILE, &header_bytes(27, 0x2A80), LEN).expect("parses");
    assert_eq!(header.file_count, 15);
    assert_eq!(header.entry_count, 27);
    assert_eq!(header.entry_table_offset, 0x2A80);
    assert_eq!(header.content_flags, 0xA000000);
    assert_eq!(header.pfs_image_offset, 0x1000);
    assert_eq!(header.pfs_image_size, 0x2000);
    assert_eq!(header.pfs_cache_size, 0x880000);
    assert_eq!(header.title_id(), "CUSA03235");
}

#[test]
fn a_bad_magic_is_refused_with_both_magics_named() {
    let mut bytes = header_bytes(0, 0x40);
    bytes[0..4].copy_from_slice(&constants::ELF_MAGIC);
    let error = cnt::parse_header(FILE, &bytes, LEN).expect_err("refused");
    assert_eq!(
        error.reason,
        Reason::BadMagic {
            expected: constants::TITLE_DATA_MAGIC,
            found: constants::ELF_MAGIC,
        }
    );
    assert_eq!(error.offset, 0);
}

#[test]
fn a_table_that_leaves_the_file_is_out_of_range() {
    let error = cnt::parse_header(FILE, &header_bytes(27, 0x3F00), LEN).expect_err("refused");
    assert_eq!(error.reason, Reason::FieldOutOfRange);
    assert_eq!(error.field, "entry table");
    assert_eq!(error.offset, 0x18);
}

#[test]
fn a_pkg_size_beyond_the_file_is_out_of_range() {
    let mut bytes = header_bytes(0, 0x40);
    bytes[0x430..0x438].copy_from_slice(&(LEN * 2).to_be_bytes());
    let error = cnt::parse_header(FILE, &bytes, LEN).expect_err("refused");
    assert_eq!(error.field, "pkg size");
}

#[test]
fn an_image_whose_end_overflows_is_out_of_range() {
    let mut bytes = header_bytes(1, 0x40);
    bytes[0x410..0x418].copy_from_slice(&u64::MAX.to_be_bytes());
    let error = cnt::parse_header(FILE, &bytes, LEN).expect_err("refused");
    assert_eq!(error.field, "pfs image");
    assert_eq!(error.reason, Reason::FieldOutOfRange);
}

#[test]
fn entry_rows_parse_and_keep_their_raw_big_endian_bytes() {
    let table = [
        entry_row(constants::ENTRY_ID_PARAM_SFO, 0x2000, 0x100),
        entry_row(constants::ENTRY_ID_ICON0, 0x2100, 0x1000),
    ]
    .concat();
    let entries = cnt::parse_entries(FILE, &table, 2, 0x40).expect("parses");
    assert_eq!(entries[0].id, 0x1000);
    assert_eq!(entries[0].offset, 0x2000);
    assert_eq!(entries[1].id, 0x1200);
    assert_eq!(entries[1].size, 0x1000);

    let raw = entries[0].raw_row();
    assert_eq!(&raw[0..4], &0x1000u32.to_be_bytes());
    assert_eq!(&raw[16..20], &0x2000u32.to_be_bytes());
    assert!(raw[4..16].iter().all(|byte| *byte == 0));
}

#[test]
fn a_truncated_entry_table_is_an_error() {
    let table = [entry_row(1, 0, 0), entry_row(2, 0, 0)].concat();
    let error = cnt::parse_entries(FILE, &table[..40], 2, 0x40).expect_err("refused");
    assert_eq!(error.reason, Reason::Truncated);
    assert_eq!(error.offset, 0x40);
}

#[test]
fn entries_are_found_by_id() {
    let table = [
        entry_row(constants::ENTRY_ID_PARAM_SFO, 0x2000, 0x100),
        entry_row(constants::ENTRY_ID_ICON0, 0x2100, 0x1000),
    ]
    .concat();
    let entries = cnt::parse_entries(FILE, &table, 2, 0x40).expect("parses");
    assert_eq!(
        cnt::entry_by_id(&entries, constants::ENTRY_ID_ICON0)
            .expect("found")
            .offset,
        0x2100
    );
    assert!(cnt::entry_by_id(&entries, 0x10).is_none());
}
