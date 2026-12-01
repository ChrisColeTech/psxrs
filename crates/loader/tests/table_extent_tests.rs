#![allow(clippy::expect_used)]

mod support;

use std::collections::BTreeSet;
use std::ops::Range;

use loader::model::Fde;

/// `lea rcx,[rip+0]; movsxd rax,[rcx+rax*4]; add rax,rcx; jmp rax`: a switch on eax that no
/// compare bounds (GTA VI `0x140c7797b`, where `shr r10d,29` already did).
const SWITCH: [u8; 16] = [
    0x48, 0x8d, 0x0d, 0, 0, 0, 0, 0x48, 0x63, 0x04, 0x81, 0x48, 0x01, 0xc8, 0xff, 0xe0,
];

/// The number of proven table entries and the offsets of the decoded instructions, for `code`
/// with `tables` laid out one after the other from the next multiple of 4, each behind the
/// `lea` at its first offset, then one entry that leads out of the function. `unwind` holds
/// the ranges of the FDEs.
fn proven(
    mut code: Vec<u8>,
    tables: &[(usize, Vec<usize>)],
    unwind: &[Range<usize>],
) -> (u64, BTreeSet<usize>) {
    while !code.len().is_multiple_of(4) {
        code.push(0xcc);
    }
    for (lea, targets) in tables {
        let table = code.len();
        let displacement = (table - (lea + 7)) as i32;
        code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
        for target in targets {
            code.extend((*target as i32 - table as i32).to_le_bytes());
        }
    }
    code.extend([0; 4]);
    let data = support::elf(0xfe10, &code, false);
    let mut image = loader::formats::parse("extent.elf", &data).expect("parse");
    for range in unwind {
        image.fdes.push(Fde {
            address: 0,
            cie: 0,
            start: 0x1000 + range.start as u64,
            size: range.len() as u64,
            lsda_address: None,
            lsda: None,
        });
    }
    let analysis = loader::analysis::cfg::analyze_strong(&image, &data, &[0x1000]).expect("cfg");
    let decoded = analysis.code_extents.keys();
    let starts = decoded.map(|address| (address - 0x1000) as usize).collect();
    (analysis.counts.jump_table_candidates, starts)
}

fn one_switch(unwind: &[Range<usize>]) -> (u64, bool) {
    let mut code = SWITCH.to_vec();
    code.extend([0x90, 0xc3].repeat(3));
    let (entries, starts) = proven(code, &[(0, vec![16, 18, 20])], unwind);
    (entries, [16, 18, 20].iter().all(|arm| starts.contains(arm)))
}

#[test]
fn an_unbounded_table_ends_where_its_entries_leave_the_function() {
    let whole = 0..22;
    assert_eq!(one_switch(&[whole]), (3, true));
}

#[test]
fn without_an_unwind_record_an_unbounded_table_is_not_guessed() {
    assert_eq!(one_switch(&[]), (0, false));
}

/// An entry into the middle of an instruction is not one: `mov eax,0xc3` holds a `ret`.
#[test]
fn an_entry_inside_an_instruction_ends_the_table() {
    let mut code = SWITCH.to_vec();
    code.extend([0xb8, 0xc3, 0, 0, 0, 0xc3]);
    let whole = 0..code.len();
    let (entries, starts) = proven(code, &[(0, vec![16, 17])], &[whole]);
    assert_eq!((entries, starts.contains(&16)), (1, true));
    assert!(!starts.contains(&17));
}

/// The next table belongs to another function (Neptunia x SK `0x14000bdee`: the entry after its
/// last is the first of the table at `0x1408a4f2c`). That function calls itself in its only
/// case, and read from the first table the entry leads four bytes before it, into this
/// function's unused `nop; nop; nop; ret`.
#[test]
fn a_table_ends_where_the_table_of_another_function_begins() {
    let mut code = vec![0xe8, 0x15, 0, 0, 0];
    code.extend(SWITCH);
    code.extend([0xc3, 0x90, 0x90, 0x90, 0xc3]);
    let other = code.len();
    assert_eq!(other, 26);
    code.extend(SWITCH);
    let tables = [(5, vec![21]), (other, vec![other])];
    let (entries, starts) = proven(code, &tables, &[0..other, other..other + 16]);
    assert_eq!(entries, 2);
    assert!(starts.contains(&21) && !starts.contains(&22));
}

/// The same two tables with `cmp eax,1; ja out` before the first switch: the compare leaves
/// room for an entry the first table does not have (GTA VI `0x143686eb1`, where the last value
/// is excluded another way), and it is read before the other function's `lea` is decoded.
#[test]
fn a_compare_bound_past_the_next_table_is_cut_there() {
    let mut code = vec![0xe8, 0x1a, 0, 0, 0, 0x83, 0xf8, 0x01, 0x77, 0x10];
    code.extend(SWITCH);
    code.extend([0xc3, 0x90, 0x90, 0x90, 0xc3]);
    let other = code.len();
    assert_eq!(other, 31);
    code.extend(SWITCH);
    let tables = [(10, vec![26]), (other, vec![other])];
    let (entries, starts) = proven(code, &tables, &[0..other, other..other + 16]);
    assert_eq!(entries, 2);
    assert!(starts.contains(&26) && !starts.contains(&27));
}

/// The second arm is a switch itself, and its table lies right after the first one's. Read from
/// the first table, its entries lead eight bytes before their arms, into the padding of nops
/// there, so only the `lea` behind the second arm says where the first table ends.
#[test]
fn a_table_ends_where_the_table_of_a_switch_in_its_arm_begins() {
    let mut code = SWITCH.to_vec();
    code.extend([0x90, 0xc3]);
    let inner = code.len();
    code.extend(SWITCH);
    code.extend([0x90; 16]);
    let first = code.len();
    code.extend([0x90, 0xc3, 0x90, 0xc3]);
    let tables = [(0, vec![16, inner]), (inner, vec![first, first + 2])];
    let whole = 0..code.len();
    let (entries, starts) = proven(code, &tables, &[whole]);
    let arms = [16, inner, first, first + 2];
    assert_eq!(entries, 4);
    assert!(arms.iter().all(|arm| starts.contains(arm)));
    assert!(!starts.contains(&(first - 8)));
}
