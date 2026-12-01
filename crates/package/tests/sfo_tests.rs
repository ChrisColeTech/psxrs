//! `param.sfo` parsing on a built fixture in the measured layout (16-byte index entries, keys
//! before values): the `\0PSF` header, the index and the key/value tables, plus the refusals for
//! a bad magic and missing TITLE/TITLE_ID.

use package::formats::sfo;
use package::model::error::Reason;

const FILE: &str = "synthetic.pkg";

/// Builds a PSF image in the real layout: header, 16-byte index entries, key strings, values.
/// The value offsets match the packed data region the real images use.
fn fixture(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut key_offsets = Vec::new();
    for (key, _) in entries {
        key_offsets.push(keys.len() as u16);
        keys.extend_from_slice(key.as_bytes());
        keys.push(0);
    }
    let mut values = Vec::new();
    let mut value_offsets = Vec::new();
    for (_, value) in entries {
        value_offsets.push(values.len() as u32);
        values.extend_from_slice(value.as_bytes());
        values.push(0);
    }

    let index_offset = 0x14u32;
    let key_table = index_offset + (entries.len() * 16) as u32;
    let data_table = key_table + keys.len() as u32;
    let mut out = Vec::new();
    out.extend_from_slice(&[0x00, 0x50, 0x53, 0x46]);
    out.extend_from_slice(&0x00000101u32.to_le_bytes());
    out.extend_from_slice(&key_table.to_le_bytes());
    out.extend_from_slice(&data_table.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (index, (_, value)) in entries.iter().enumerate() {
        let mut row = [0u8; 16];
        row[0..2].copy_from_slice(&key_offsets[index].to_le_bytes());
        row[2..4].copy_from_slice(&0x0404u16.to_le_bytes());
        row[4..8].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[8..12].copy_from_slice(&(value.len() as u32 + 1).to_le_bytes());
        row[12..16].copy_from_slice(&value_offsets[index].to_le_bytes());
        out.extend_from_slice(&row);
    }
    out.extend_from_slice(&keys);
    out.extend_from_slice(&values);
    out
}

#[test]
fn title_title_id_and_app_ver_are_pulled() {
    let data = fixture(&[
        ("APP_VER", "01.03"),
        ("TITLE", "Senran Kagura Estival Versus"),
        ("TITLE_ID", "CUSA03235"),
        ("CONTENT_ID", "UP1023-CUSA03235_00-0000000000000000"),
        ("CATEGORY", "gp"),
    ]);
    let parsed = sfo::parse(FILE, 0x2C00, &data).expect("parses");
    assert_eq!(parsed.category, "gp");
    assert_eq!(parsed.title, "Senran Kagura Estival Versus");
    assert_eq!(parsed.title_id, "CUSA03235");
    assert_eq!(parsed.app_ver, "01.03");
    assert_eq!(parsed.content_id, "UP1023-CUSA03235_00-0000000000000000");
}

#[test]
fn unknown_keys_are_skipped_and_missing_app_ver_is_empty() {
    let data = fixture(&[
        ("CATEGORY", "gd"),
        ("TITLE", "Some Game"),
        ("TITLE_ID", "CUSA00000"),
    ]);
    let parsed = sfo::parse(FILE, 0, &data).expect("parses");
    assert_eq!(parsed.title, "Some Game");
    assert_eq!(parsed.app_ver, "");
}

#[test]
fn a_bad_psf_magic_is_refused() {
    let mut data = fixture(&[("TITLE", "t"), ("TITLE_ID", "x")]);
    data[0..4].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    let error = sfo::parse(FILE, 0x2C00, &data).expect_err("refused");
    assert_eq!(
        error.reason,
        Reason::BadMagic {
            expected: package::constants::PSF_MAGIC,
            found: [0xDE, 0xAD, 0xBE, 0xEF],
        }
    );
    assert_eq!(error.offset, 0x2C00);
}

#[test]
fn a_missing_title_or_title_id_is_an_error() {
    let no_title = fixture(&[("TITLE_ID", "CUSA00000")]);
    let error = sfo::parse(FILE, 0, &no_title).expect_err("refused");
    assert_eq!(error.field, "param.sfo TITLE");

    let no_id = fixture(&[("TITLE", "A Game")]);
    let error = sfo::parse(FILE, 0, &no_id).expect_err("refused");
    assert_eq!(error.field, "param.sfo TITLE_ID");
}

/// A four-byte entry of the integer format reads as its little-endian value; an entry of
/// another length, or a key the image does not hold, is not an integer.
#[test]
fn integer_entries_read_by_key() {
    let data = fixture(&[
        ("TITLE", "t"),
        ("TITLE_ID", "x"),
        ("USER_DEFINED_PARAM_1", "\u{7}\0\0"),
        ("USER_DEFINED_PARAM_2", "\u{1}\u{2}\0"),
    ]);
    let read = |key| sfo::integer(FILE, 0, &data, key).expect("parses");
    assert_eq!(read("USER_DEFINED_PARAM_1"), Some(7));
    assert_eq!(read("USER_DEFINED_PARAM_2"), Some(0x201));
    assert_eq!(read("USER_DEFINED_PARAM_3"), None);
    assert_eq!(read("TITLE"), None);
    assert!(sfo::integer(FILE, 0, &data[..10], "TITLE").is_err());
}

#[test]
fn a_truncated_image_is_an_error() {
    let data = fixture(&[("TITLE", "t"), ("TITLE_ID", "x")]);
    let error = sfo::parse(FILE, 0, &data[..10]).expect_err("refused");
    assert_eq!(error.reason, Reason::Truncated);
}

#[test]
fn an_out_of_range_table_is_an_error() {
    let mut data = fixture(&[("TITLE", "t"), ("TITLE_ID", "x")]);
    // Push the key table beyond the data's end.
    let beyond = data.len() as u32 + 16;
    data[8..12].copy_from_slice(&beyond.to_le_bytes());
    let error = sfo::parse(FILE, 0, &data).expect_err("refused");
    assert_eq!(error.reason, Reason::FieldOutOfRange);
    assert_eq!(error.field, "param.sfo tables");
}
