use super::*;
use crate::analysis::cfg;

const BASE: u64 = 0x1000;

/// A one-segment executable ELF whose code starts at `BASE`.
fn image(code: &[u8]) -> (ElfImage, Vec<u8>) {
    let mut data = vec![0u8; 0x200 + code.len()];
    data[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    data[0x10..0x12].copy_from_slice(&0xfe10u16.to_le_bytes());
    data[0x12..0x14].copy_from_slice(&62u16.to_le_bytes());
    data[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
    data[0x18..0x20].copy_from_slice(&BASE.to_le_bytes());
    data[0x20..0x28].copy_from_slice(&0x40u64.to_le_bytes());
    data[0x34..0x36].copy_from_slice(&64u16.to_le_bytes());
    data[0x36..0x38].copy_from_slice(&56u16.to_le_bytes());
    data[0x38..0x3a].copy_from_slice(&1u16.to_le_bytes());
    data[0x40..0x44].copy_from_slice(&1u32.to_le_bytes());
    data[0x44..0x48].copy_from_slice(&5u32.to_le_bytes());
    data[0x48..0x50].copy_from_slice(&0x200u64.to_le_bytes());
    data[0x50..0x58].copy_from_slice(&BASE.to_le_bytes());
    data[0x60..0x68].copy_from_slice(&(code.len() as u64).to_le_bytes());
    data[0x68..0x70].copy_from_slice(&(code.len() as u64).to_le_bytes());
    data[0x70..0x78].copy_from_slice(&0x10u64.to_le_bytes());
    data[0x200..].copy_from_slice(code);
    let parsed = crate::formats::parse("fixture.elf", &data).unwrap();
    (parsed, data)
}

/// Strong `nop x4; ret` at 0x1000 and `ret` at 0x1020; between them a demand function at 0x1008
/// (`jmp target`) and another at 0x100a (`ret`), then `nop; ret` at 0x1010 nothing else reaches.
fn resolved(target: u8) -> (BTreeSet<u64>, Vec<u64>) {
    let mut code = vec![0xcc; 0x21];
    code[..5].copy_from_slice(&[0x90, 0x90, 0x90, 0x90, 0xc3]);
    code[8..11].copy_from_slice(&[0xeb, target.wrapping_sub(0x0a), 0xc3]);
    code[0x10..0x12].copy_from_slice(&[0x90, 0xc3]);
    code[0x20] = 0xc3;
    let (image, data) = image(&code);
    let strong = cfg::analyze_strong(&image, &data, &[BASE, BASE + 0x20]).unwrap();
    let seeds = [BASE + 8, BASE + 0xa];
    let (roots, functions) = resolve(&image, &data, &strong, seeds).unwrap();
    (roots, functions.iter().map(|value| value.start).collect())
}

/// The shape of GTA VI `0x1401f45c6`: the target is past the next root and decoded by nothing.
#[test]
fn a_demand_jump_past_the_next_root_gets_a_function() {
    let (roots, demand) = resolved(0x10);
    assert_eq!(roots, BTreeSet::from([BASE, BASE + 0x20]));
    assert_eq!(demand, [BASE + 8, BASE + 0xa, BASE + 0x10]);
}

/// The shape of GTA VI `0x1401f45a6`: the target is in the middle of a strong function.
#[test]
fn a_demand_jump_into_a_strong_function_splits_it() {
    let (roots, demand) = resolved(0x02);
    assert_eq!(roots, BTreeSet::from([BASE, BASE + 2, BASE + 0x20]));
    assert_eq!(demand, [BASE + 8, BASE + 0xa]);
}

/// `pl` (`jo +0x6c`) of a string past the last proven instruction (Burst Re:Newal
/// `0x14043af3f`): its target decodes, and it is not code.
#[test]
fn a_jump_decoded_from_a_string_outside_the_code_adds_nothing() {
    let mut code = vec![0x90; 0x100];
    code[..1].copy_from_slice(&[0xc3]);
    code[0x10..0x1c].copy_from_slice(b"pl11_weapon0");
    let (image, data) = image(&code);
    let strong = cfg::analyze_strong(&image, &data, &[BASE]).unwrap();
    let seeds = [BASE + 0x10, BASE + 0x12];
    let (roots, functions) = resolve(&image, &data, &strong, seeds).unwrap();
    assert_eq!(roots, BTreeSet::from([BASE]));
    let starts: Vec<u64> = functions.iter().map(|value| value.start).collect();
    assert_eq!(starts, seeds);
    assert!(functions.iter().all(|function| !function.in_code));
}
