//! Synthetic SELF fixtures (docs/00 §5): a blocked SELF unwraps to its ELF with the section
//! headers dropped; encrypted and compressed segments are refused by name; size mismatches and
//! out-of-range headers are refused.

use psxrs_package::formats::selfelf;
use psxrs_package::model::error::Reason;

/// A SELF with one blocked entry for program header 1 of 2 (PS5 magic).
fn sample() -> Vec<u8> {
    let entries = 1usize;
    let elf_off = 0x20 + entries * 0x20;
    let mut b = vec![0u8; 0x400];
    b[..4].copy_from_slice(&psxrs_package::constants::SELF_MAGIC_PS5);
    b[0x18..0x1A].copy_from_slice(&(entries as u16).to_le_bytes());
    let props: u64 = (1 << 11) | (1 << 2) | (1 << 20);
    b[0x20..0x28].copy_from_slice(&props.to_le_bytes());
    b[0x28..0x30].copy_from_slice(&0x300u64.to_le_bytes());
    b[0x30..0x38].copy_from_slice(&4u64.to_le_bytes());
    b[0x38..0x40].copy_from_slice(&4u64.to_le_bytes());
    let e = elf_off;
    b[e..e + 4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    b[e + 0x10..e + 0x12].copy_from_slice(&0xFE10u16.to_le_bytes());
    b[e + 0x20..e + 0x28].copy_from_slice(&0x40u64.to_le_bytes());
    b[e + 0x28..e + 0x30].copy_from_slice(&0x999u64.to_le_bytes());
    b[e + 0x36..e + 0x38].copy_from_slice(&56u16.to_le_bytes());
    b[e + 0x38..e + 0x3A].copy_from_slice(&2u16.to_le_bytes());
    let ph1 = e + 0x40 + 56;
    b[ph1..ph1 + 4].copy_from_slice(&1u32.to_le_bytes());
    b[ph1 + 8..ph1 + 16].copy_from_slice(&0x200u64.to_le_bytes());
    b[ph1 + 32..ph1 + 40].copy_from_slice(&4u64.to_le_bytes());
    b[0x300..0x304].copy_from_slice(b"DATA");
    b
}

#[test]
fn blocked_entries_land_at_their_program_header_offsets() {
    let elf = selfelf::unwrap("eboot.bin", &sample()).expect("unwraps");
    assert!(selfelf::is_elf(&elf));
    assert_eq!(elf.len(), 0x204);
    assert_eq!(&elf[0x200..0x204], b"DATA");
    assert_eq!(selfelf::elf_type(&elf), Some(0xFE10));
    assert_eq!(
        u64::from_le_bytes(elf[0x28..0x30].try_into().expect("slice")),
        0,
        "section headers are dropped"
    );
    for byte in &elf[0x3A..0x40] {
        assert_eq!(*byte, 0, "shentsize, shnum and shstrndx are zeroed");
    }
}

#[test]
fn both_self_magics_are_recognised() {
    assert!(selfelf::is_self(&sample()));
    let mut ps4 = sample();
    ps4[..4].copy_from_slice(&psxrs_package::constants::SELF_MAGIC_PS4);
    assert!(selfelf::is_self(&ps4));
    assert!(selfelf::unwrap("eboot.bin", &ps4).is_ok());
}

#[test]
fn encrypted_segments_are_refused_by_name() {
    let mut s = sample();
    let props: u64 = (1 << 11) | (1 << 1) | (1 << 20);
    s[0x20..0x28].copy_from_slice(&props.to_le_bytes());
    let error = selfelf::unwrap("eboot.bin", &s).expect_err("encrypted");
    let Reason::UnsupportedFeature(what) = error.reason else {
        panic!("expected a named refusal, got {error}");
    };
    assert!(what.contains("encrypted"), "{what}");
}

#[test]
fn compressed_segments_are_refused_by_name() {
    let mut s = sample();
    let props: u64 = (1 << 11) | (1 << 3) | (1 << 20);
    s[0x20..0x28].copy_from_slice(&props.to_le_bytes());
    let error = selfelf::unwrap("eboot.bin", &s).expect_err("compressed");
    let Reason::UnsupportedFeature(what) = error.reason else {
        panic!("expected a named refusal, got {error}");
    };
    assert!(what.contains("compressed"), "{what}");
}

#[test]
fn a_size_mismatch_is_refused() {
    let mut s = sample();
    s[0x30..0x38].copy_from_slice(&8u64.to_le_bytes());
    assert!(selfelf::unwrap("eboot.bin", &s).is_err());
}

#[test]
fn program_headers_inside_the_elf_header_are_refused() {
    let mut s = sample();
    let e = 0x40;
    s[e + 0x20..e + 0x28].copy_from_slice(&0u64.to_le_bytes());
    s[e + 0x38..e + 0x3A].copy_from_slice(&1u16.to_le_bytes());
    assert!(selfelf::unwrap("eboot.bin", &s).is_err());
}

#[test]
fn huge_or_wrapping_segment_offsets_are_refused() {
    let ph1 = 0x40 + 0x40 + 56;
    for offset in [u64::MAX - 1, 1u64 << 45] {
        let mut s = sample();
        s[ph1 + 8..ph1 + 16].copy_from_slice(&offset.to_le_bytes());
        assert!(
            selfelf::unwrap("eboot.bin", &s).is_err(),
            "offset {offset:#x}"
        );
    }
}

#[test]
fn a_self_without_blocked_segments_is_refused() {
    let mut s = sample();
    s[0x20..0x28].copy_from_slice(&(1u64 << 2).to_le_bytes());
    let error = selfelf::unwrap("eboot.bin", &s).expect_err("no blocked");
    assert_eq!(error.field, "blocked segments");
}
