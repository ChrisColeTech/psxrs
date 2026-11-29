//! Synthetic FIH and embedded-CNT fixtures (docs/00 §5): every field is built in test code and
//! checked against the reader, including the refusals — retail byte, bare CNT, truncation.

use psxrs_package::formats::{cnt_embedded, fih};
use psxrs_package::model::error::Reason;

fn fih_bytes(signed: u8) -> Vec<u8> {
    let mut b = vec![0u8; 0x100];
    b[0..4].copy_from_slice(&[0x7F, b'F', b'I', b'H']);
    b[5] = signed;
    b[6..8].copy_from_slice(&3u16.to_le_bytes());
    b[0x10..0x18].copy_from_slice(&0x10000u64.to_le_bytes());
    b[0x18..0x20].copy_from_slice(&0x60000u64.to_le_bytes());
    b[0x20..0x28].copy_from_slice(&0x10000u64.to_le_bytes());
    b[0x58..0x60].copy_from_slice(&0x70000u64.to_le_bytes());
    b
}

#[test]
fn fih_fields_parse_little_endian() {
    let parsed = fih::parse_header("test.pkg", &fih_bytes(0), 0x80000).expect("parses");
    assert_eq!(parsed.format_version, 3);
    assert_eq!(parsed.pfs_offset, 0x10000);
    assert_eq!(parsed.pfs_size, 0x60000);
    assert_eq!(parsed.superblock_offset, 0x10000);
    assert_eq!(parsed.cnt_offset, 0x70000);
}

#[test]
fn a_retail_package_is_refused_by_name() {
    let error = fih::parse_header("test.pkg", &fih_bytes(0x80), 0x80000).expect_err("retail");
    assert!(
        matches!(error.reason, Reason::Unsupported(what) if what.contains("retail")),
        "the refusal names retail: {error}"
    );
    assert_eq!(error.offset, 0x05);
}

#[test]
fn an_unknown_signed_byte_is_an_error() {
    let error = fih::parse_header("test.pkg", &fih_bytes(0x11), 0x80000).expect_err("byte");
    assert!(matches!(error.reason, Reason::FieldOutOfRange));
}

#[test]
fn a_bare_cnt_package_is_refused_as_ps4_style() {
    let mut b = vec![0u8; 0x100];
    b[0..4].copy_from_slice(&[0x7F, b'C', b'N', b'T']);
    let error = fih::parse_header("test.pkg", &b, 0x80000).expect_err("cnt");
    assert!(
        matches!(error.reason, Reason::Unsupported(what) if what.contains("PS4")),
        "the refusal names the PS4 style: {error}"
    );
}

#[test]
fn a_wrong_magic_names_expected_and_found() {
    let mut b = fih_bytes(0);
    b[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    let error = fih::parse_header("test.pkg", &b, 0x80000).expect_err("elf");
    assert!(matches!(error.reason, Reason::BadMagic { .. }));
}

#[test]
fn a_pfs_segment_past_the_file_is_refused() {
    let error = fih::parse_header("test.pkg", &fih_bytes(0), 0x20000).expect_err("short");
    assert_eq!(error.field, "PFS segment");
    let error = fih::parse_header("test.pkg", &fih_bytes(0), 0x70050).expect_err("cnt");
    assert_eq!(error.field, "CNT offset");
}

#[test]
fn a_truncated_header_is_refused() {
    let error =
        fih::parse_header("test.pkg", &fih_bytes(0)[..0x40], 0x80000).expect_err("truncated");
    assert!(matches!(error.reason, Reason::Truncated));
}

fn cnt_bytes() -> Vec<u8> {
    let mut b = vec![0u8; 0x100];
    b[0..4].copy_from_slice(&[0x7F, b'C', b'N', b'T']);
    b[0x10..0x14].copy_from_slice(&1u32.to_be_bytes());
    b[0x18..0x1C].copy_from_slice(&0x100u32.to_be_bytes());
    b[0x20..0x28].copy_from_slice(&0x200u64.to_be_bytes());
    b[0x28..0x30].copy_from_slice(&9u64.to_be_bytes());
    let id = b"EP1004-PPSA38500_00-GRANDTHEFTAUTO00";
    b[0x40..0x40 + id.len()].copy_from_slice(id);
    b
}

#[test]
fn the_embedded_cnt_header_parses_and_keeps_the_content_id() {
    let header = cnt_embedded::parse_embedded_cnt("test.pkg", 0x70000, &cnt_bytes(), 0x80000)
        .expect("parses");
    assert_eq!(header.entry_count, 1);
    assert_eq!(header.entry_table_offset, 0x100);
    assert_eq!(header.body_offset, 0x200);
    assert_eq!(header.body_size, 9);
    assert_eq!(
        header
            .content_id
            .iter()
            .map(|b| *b as char)
            .collect::<String>(),
        "EP1004-PPSA38500_00-GRANDTHEFTAUTO00"
    );
    assert_eq!(header.title_id(), "PPSA38500");
}

#[test]
fn an_embedded_cnt_table_past_the_file_is_refused() {
    let error = cnt_embedded::parse_embedded_cnt("test.pkg", 0x70000, &cnt_bytes(), 0x70100)
        .expect_err("short");
    assert_eq!(error.field, "entry table");
}

#[test]
fn an_embedded_cnt_needs_its_magic() {
    let mut b = cnt_bytes();
    b[0..4].copy_from_slice(&[0x7F, b'F', b'I', b'H']);
    let error =
        cnt_embedded::parse_embedded_cnt("test.pkg", 0x70000, &b, 0x80000).expect_err("fih");
    assert!(matches!(error.reason, Reason::BadMagic { .. }));
}

#[test]
fn plain_relative_paths_stay_inside_their_directory() {
    assert!(cnt_embedded::is_plain_relative_path("param.json"));
    assert!(cnt_embedded::is_plain_relative_path("about/right.sprx"));
    for bad in [
        "",
        "../../.bashrc",
        "a/../../b",
        "a//b",
        "./x",
        "C:x",
        "a\\b",
        "x/",
        "a\0b",
    ] {
        assert!(
            !cnt_embedded::is_plain_relative_path(bad),
            "{bad:?} must be refused"
        );
    }
}
