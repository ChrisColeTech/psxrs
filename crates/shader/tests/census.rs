//! Finding programs inside arbitrary bytes and counting what they use.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Census, Class, Generation, find_programs};
use support::{S_ENDPGM, bytes, vop2};

const PROLOGUE: u32 = 0xbeeb_03ff;

/// A program as titles store it: the prologue with its literal, `body`, `s_endpgm`, `usage`
/// dwords of tables, then the binary-info record with the given type and hash.
fn stored(body: &[u32], usage: usize, kind: u32, hash: u32) -> Vec<u8> {
    let mut words = vec![PROLOGUE, 0];
    words.extend_from_slice(body);
    words.push(S_ENDPGM);
    let code_bytes = (words.len() * 4) as u32;
    words.extend(std::iter::repeat_n(0xdead_beef, usage));
    if words.len() % 2 == 1 {
        words.push(0);
    }
    words[1] = (words.len() / 2 - 1) as u32;
    let mut out = bytes(&words);
    out.extend_from_slice(b"OrbShdr\x07");
    out.extend_from_slice(&(code_bytes << 8 | kind << 2 | 3).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&hash.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&0x1234_5678_u32.to_le_bytes());
    out
}

#[test]
fn programs_are_found_by_record_and_prologue_literal() {
    let first = stored(&[vop2(259, 3, 256, 0)], 3, 1, 0xaaaa);
    let mut file = vec![0x55; 13]; // programs need no alignment inside a file
    file.extend_from_slice(&first);
    file.extend_from_slice(b"padding between programs");
    let second_at = file.len();
    file.extend_from_slice(&stored(&[], 0, 4, 0xbbbb));
    let found = find_programs(&file);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].code_offset, Some(13));
    assert_eq!(found[0].code_bytes, 16);
    assert_eq!(
        (found[0].kind, found[0].version, found[0].hash),
        (1, 7, 0xaaaa)
    );
    assert_eq!(found[0].crc32, 0x1234_5678);
    assert_eq!(
        found[0].info_offset,
        13 + 32,
        "four code dwords, three usage, one pad"
    );
    assert_eq!(found[1].code_offset, Some(second_at));
    assert_eq!((found[1].kind, found[1].code_bytes), (4, 12));
}

#[test]
fn a_record_without_its_code_is_reported_unlocated() {
    let mut file = stored(&[], 0, 0, 1);
    file[4] ^= 1; // the prologue literal no longer points at the record
    let found = find_programs(&file);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].code_offset, None);
    let mut census = Census::default();
    census.add(Generation::Gfx7, &file);
    assert_eq!(
        (census.records, census.unlocated, census.programs),
        (1, 1, 0)
    );
    assert!(
        find_programs(b"OrbShdr").is_empty(),
        "a truncated record is not a record"
    );
}

#[test]
fn census_counts_distinct_programs_opcodes_and_features() {
    // exp pos0 (done) and a forward conditional branch over one instruction.
    let vertex = [
        0xbf84_0001, // s_cbranch_scc0 +1
        vop2(259, 3, 256, 0),
        0xf800_08cf, // exp pos0 v3, v4, v5, v6 done
        0x0605_0403,
    ];
    let pixel = [0xf800_180f, 0x0302_0100]; // exp mrt0 ... done vm
    let mut file = stored(&vertex, 2, 1, 10);
    file.extend_from_slice(&stored(&pixel, 0, 0, 11));
    file.extend_from_slice(&stored(&vertex, 2, 1, 10)); // the same program again
    let mut census = Census::default();
    census.add(Generation::Gfx7, &file);
    assert_eq!(
        (census.records, census.programs, census.undecoded),
        (3, 2, 0)
    );
    // prologue + 3 + endpgm, and prologue + 1 + endpgm.
    assert_eq!(census.instructions, 5 + 3);
    assert_eq!(census.opcodes[&(Class::Exp, 0)], 2);
    assert_eq!(
        census.opcodes[&(Class::Sop1, 3)],
        2,
        "the prologue is s_mov_b32"
    );
    assert_eq!(census.opcodes[&(Class::Sopp, 1)], 2);
    assert_eq!(census.features["branch"], 1);
    assert!(!census.features.contains_key("backward branch (loop)"));
    assert_eq!(census.features["export: position"], 1);
    assert_eq!(census.features["export: render target"], 1);
    assert_eq!(census.kind_roles[&(1, "exports a position")], 1);
    assert_eq!(census.kind_roles[&(0, "exports only colour or depth")], 1);
    assert_eq!(census.tail_bytes, 0);
}

#[test]
fn a_branch_past_an_end_keeps_the_program_going() {
    // s_cbranch_scc0 +1 jumps over the first s_endpgm, so the program ends at the second.
    let body = [0xbf84_0001, S_ENDPGM, vop2(259, 3, 256, 0)];
    let mut census = Census::default();
    census.add(Generation::Gfx7, &stored(&body, 0, 1, 5));
    assert_eq!((census.programs, census.instructions), (1, 5));
    assert_eq!(census.opcodes[&(Class::Sopp, 1)], 2);

    // Bytes after the real end are not decoded: an undecodable word there is only tail.
    let body = [S_ENDPGM, 0xdc00_0000];
    let mut census = Census::default();
    census.add(Generation::Gfx7, &stored(&body, 0, 1, 6));
    assert_eq!(
        (census.programs, census.undecoded, census.tail_bytes),
        (1, 0, 8)
    );

    // An undecodable word inside the program is counted by the field that failed.
    let mut census = Census::default();
    census.add(Generation::Gfx7, &stored(&[0xdc00_0000], 0, 1, 7));
    assert_eq!((census.programs, census.undecoded), (0, 1));
    assert_eq!(census.decode_errors["instruction class"], 1);
}
