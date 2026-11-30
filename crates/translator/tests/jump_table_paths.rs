#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use translator::{EmitOptions, decode_instruction_extents, emit_chunks, recognize_jump_tables};

/// Estival `0x1404601e9`'s switch: `cmp rcx,2; jbe in_range`, an out-of-range path between the
/// branch and the in-range block (`xor edi,edi` twice, `ret`), eight more instructions, then
/// `lea rax,[rip+table] / movsxd rcx,[rax+rcx*4] / add rcx,rax / jmp rcx` and three `nop; ret`
/// arms. Along the path the `cmp` is eleven instructions before the load; in address order it
/// is thirteen.
fn switch() -> (translator::DecodedFunction, Vec<u64>) {
    let mut code: Vec<Vec<u8>> = vec![vec![0x48, 0x83, 0xf9, 0x02], vec![0x76, 0x05]];
    code.extend([vec![0x31, 0xff], vec![0x31, 0xff], vec![0xc3]]);
    code.extend(std::iter::repeat_n(vec![0x31, 0xff], 8));
    assemble(code)
}

/// inFAMOUS libSceFios2 `0x14000f5f4`'s switch: `cmp bx,2; ja +0; movzx ecx,bx`, then the table
/// load; with `narrow` the compare is `cmp bl,2`, which bounds only the low byte the copy reads.
fn zero_extended(narrow: bool) -> (translator::DecodedFunction, Vec<u64>) {
    let compare = if narrow {
        vec![0x80, 0xfb, 0x02]
    } else {
        vec![0x66, 0x83, 0xfb, 0x02]
    };
    let code = vec![compare, vec![0x77, 0x00], vec![0x0f, 0xb7, 0xcb]];
    assemble(code)
}

/// Appends `lea rax,[rip+table] / movsxd rcx,[rax+rcx*4] / add rcx,rax / jmp rcx` and three
/// `nop; ret` arms to `code`, lays the relative table after them and decodes the function.
fn assemble(code: Vec<Vec<u8>>) -> (translator::DecodedFunction, Vec<u64>) {
    let tail = [
        vec![0x48, 0x8d, 0x05, 0, 0, 0, 0],
        vec![0x48, 0x63, 0x0c, 0x88],
        vec![0x48, 0x01, 0xc1],
        vec![0xff, 0xe1],
    ];
    assemble_tail(code, tail)
}

/// `assemble` with its own `lea` (displacement zero; patched), load, add and jump.
fn assemble_tail(
    mut code: Vec<Vec<u8>>,
    tail: [Vec<u8>; 4],
) -> (translator::DecodedFunction, Vec<u64>) {
    let lea = code.len();
    code.extend(tail);
    let first_arm = code.len();
    code.extend([
        vec![0x90],
        vec![0xc3],
        vec![0x90],
        vec![0xc3],
        vec![0x90],
        vec![0xc3],
    ]);
    let mut extents = Vec::new();
    let mut at = 0x1000u64;
    for bytes in &code {
        extents.push((at, bytes.clone()));
        at += bytes.len() as u64;
    }
    let table = (at + 3) & !3;
    let arms: Vec<u64> = (0..3).map(|n| extents[first_arm].0 + n * 2).collect();
    let lea_end = extents[lea].0 + 7;
    extents[lea].1[3..7].copy_from_slice(&((table - lea_end) as i32).to_le_bytes());
    let mut image = vec![0u8; (table - 0x1000) as usize + 12];
    for (ip, bytes) in &extents {
        let start = (*ip - 0x1000) as usize;
        image[start..start + bytes.len()].copy_from_slice(bytes);
    }
    for (slot, arm) in arms.iter().enumerate() {
        let entry = (*arm as i64 - table as i64) as i32;
        let start = (table - 0x1000) as usize + slot * 4;
        image[start..start + 4].copy_from_slice(&entry.to_le_bytes());
    }
    let function = decode_instruction_extents("taken", 0x1000, &extents, 0)
        .unwrap()
        .with_image(0x1000, Arc::from(image));
    (function, arms)
}

#[test]
fn a_bound_on_the_taken_edge_is_found_along_the_path() {
    let (function, arms) = switch();
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, arms);
    let c = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
    assert!(
        c.contains(&format!("case 0x{:x}ull:goto L_{:x};", arms[0], arms[0])),
        "{c}"
    );
}

#[test]
fn a_zero_extending_copy_of_the_compared_register_is_bounded() {
    let (function, arms) = zero_extended(false);
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, arms);
    let (narrow, _) = zero_extended(true);
    assert!(recognize_jump_tables(&narrow).is_empty());
}

/// libc memcpy's shape (Peach Beach Splash `0x14154c0d5`): `cmp rdx,2; ja +0; lea rcx,[table];
/// movsxd rdx,[rcx+rdx*4]; add rcx,rdx; jmp rcx`: the jump register holds the table base.
#[test]
fn a_table_added_to_its_base_register_is_recognized() {
    let tail = [
        vec![0x48, 0x8d, 0x0d, 0, 0, 0, 0],
        vec![0x48, 0x63, 0x14, 0x91],
        vec![0x48, 0x01, 0xd1],
        vec![0xff, 0xe1],
    ];
    let code = vec![vec![0x48, 0x83, 0xfa, 0x02], vec![0x77, 0x00]];
    let (function, arms) = assemble_tail(code, tail.clone());
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, arms);
    // memcpy's own test is "below": `cmp rdx,3; jae` proves three entries, not four (a fourth
    // would read past the table).
    let code = vec![vec![0x48, 0x83, 0xfa, 0x03], vec![0x73, 0x00]];
    let (function, arms) = assemble_tail(code, tail);
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, arms);
}

/// A write to the selector after the bound, on the path, proves nothing.
#[test]
fn a_selector_written_after_the_bound_is_not_bounded() {
    let (function, _) = switch();
    let mut extents: Vec<(u64, Vec<u8>)> = function
        .instructions
        .iter()
        .map(|instruction| (instruction.ip(), function_bytes(&function, instruction)))
        .collect();
    // The fourth filler becomes `xor ecx,ecx` (31 c9), a write to the selector.
    let filler = extents.iter().position(|(ip, _)| *ip == 0x1011).unwrap();
    extents[filler].1 = vec![0x31, 0xc9];
    let mut image = function.image.to_vec();
    image[0x11..0x13].copy_from_slice(&[0x31, 0xc9]);
    let written = decode_instruction_extents("written", 0x1000, &extents, 0)
        .unwrap()
        .with_image(0x1000, Arc::from(image));
    assert!(recognize_jump_tables(&written).is_empty());
}

fn function_bytes(
    function: &translator::DecodedFunction,
    instruction: &iced_x86::Instruction,
) -> Vec<u8> {
    let start = (instruction.ip() - 0x1000) as usize;
    function.image[start..start + instruction.len()].to_vec()
}
