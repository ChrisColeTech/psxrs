use super::*;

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

fn emitted(functions: &[LiftFunction]) -> Vec<u64> {
    functions
        .iter()
        .flat_map(|function| function.instructions.iter().map(|i| i.address))
        .collect()
}

#[test]
fn dense_demand_roots_emit_every_instruction_once() {
    // 64 roots 15 bytes apart over one straight run of single-byte NOPs ending in one RET: the
    // shape of the relocation-target runs that made 64 copies of the same tail (G13).
    let mut code = vec![0x90u8; 64 * 15];
    code.push(0xc3);
    let (image, data) = image(&code);
    let roots: Vec<u64> = (0..64).map(|n| BASE + n * 15).collect();
    let functions = discover(&image, &data, roots.clone(), &BTreeSet::new()).unwrap();
    assert_eq!(functions.len(), 64);
    let addresses = emitted(&functions);
    let unique: BTreeSet<u64> = addresses.iter().copied().collect();
    assert_eq!(
        addresses.len(),
        unique.len(),
        "an instruction was emitted twice"
    );
    assert_eq!(unique.len(), code.len());
    for (function, root) in functions.iter().zip(&roots) {
        assert_eq!(function.start, *root);
        let expected = if *root == roots[63] { 16 } else { 15 };
        assert_eq!(function.instructions.len(), expected, "root {root:#x}");
    }
}

#[test]
fn a_demand_function_stops_at_the_next_strong_root() {
    let mut code = vec![0x90u8; 32];
    code.push(0xc3);
    let (image, data) = image(&code);
    let strong = BTreeSet::from([BASE + 20]);
    let functions = discover(&image, &data, [BASE + 4], &strong).unwrap();
    assert_eq!(functions.len(), 1);
    assert_eq!(functions[0].start, BASE + 4);
    assert_eq!(functions[0].end, BASE + 20);
}

#[test]
fn called_targets_become_roots_and_bound_their_caller() {
    // root: call +3 (to BASE+8); nop; nop; nop; ret | BASE+8: nop; ret
    let code = [0xe8, 0x03, 0, 0, 0, 0x90, 0x90, 0xc3, 0x90, 0xc3];
    let (image, data) = image(&code);
    let functions = discover(&image, &data, [BASE], &BTreeSet::new()).unwrap();
    let starts: Vec<u64> = functions.iter().map(|function| function.start).collect();
    assert_eq!(starts, vec![BASE, BASE + 8]);
    assert_eq!(functions[0].end, BASE + 8);
    let addresses = emitted(&functions);
    let unique: BTreeSet<u64> = addresses.iter().copied().collect();
    assert_eq!(addresses.len(), unique.len());
}

#[test]
fn strong_roots_are_never_demand_functions() {
    let code = [0x90, 0xc3];
    let (image, data) = image(&code);
    let functions = discover(&image, &data, [BASE], &BTreeSet::from([BASE])).unwrap();
    assert!(functions.is_empty());
}
