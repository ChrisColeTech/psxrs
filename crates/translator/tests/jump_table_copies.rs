#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use iced_x86::{Decoder, DecoderOptions};
use translator::{decode_instruction_extents, recognize_jump_tables};

/// `prefix` (which copies esi to ecx and compares) then `ja end; lea rax,[table];
/// movsxd rcx,[rax+rcx*4]; add rcx,rax; jmp rcx` and three `nop; ret` arms, the table at 0x1080.
/// Returns the decoded function and the three arm addresses.
fn switch(prefix: &[u8]) -> (translator::DecodedFunction, Vec<u64>) {
    let mut code = prefix.to_vec();
    let ja = code.len();
    code.extend([0x77, 0]);
    let lea = code.len();
    code.extend([0x48, 0x8d, 0x05, 0, 0, 0, 0]);
    code.extend([0x48, 0x63, 0x0c, 0x88, 0x48, 0x01, 0xc1, 0xff, 0xe1]);
    let arms: Vec<u64> = (0..3)
        .map(|n| 0x1000 + (code.len() + n * 2) as u64)
        .collect();
    code.extend([0x90, 0xc3, 0x90, 0xc3, 0x90, 0xc3]);
    code[ja + 1] = (code.len() - 2 - (ja + 2)) as u8;
    let displacement = 0x80 - (lea + 7) as i32;
    code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
    let mut image = vec![0u8; 0x8c];
    image[..code.len()].copy_from_slice(&code);
    for (slot, arm) in arms.iter().enumerate() {
        let entry = *arm as i32 - 0x1080;
        image[0x80 + slot * 4..0x84 + slot * 4].copy_from_slice(&entry.to_le_bytes());
    }
    let mut decoder = Decoder::with_ip(64, &code, 0x1000, DecoderOptions::NONE);
    let mut extents = Vec::new();
    while decoder.can_decode() {
        let instruction = decoder.decode();
        let at = (instruction.ip() - 0x1000) as usize;
        extents.push((instruction.ip(), code[at..at + instruction.len()].to_vec()));
    }
    let function = decode_instruction_extents("copy", 0x1000, &extents, 0)
        .unwrap()
        .with_image(0x1000, Arc::from(image));
    (function, arms)
}

#[test]
fn a_bound_on_the_copied_register_proves_the_table() {
    // mov ecx,esi ; cmp esi,2  (Estival libc 0x546c0)
    let (function, arms) = switch(&[0x89, 0xf1, 0x83, 0xfe, 0x02]);
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, arms);
}

#[test]
fn a_source_changed_between_copy_and_compare_proves_nothing() {
    // mov ecx,esi ; inc esi ; cmp esi,2
    let (function, _) = switch(&[0x89, 0xf1, 0xff, 0xc6, 0x83, 0xfe, 0x02]);
    assert!(recognize_jump_tables(&function).is_empty());
}

#[test]
fn a_compare_before_the_selector_is_overwritten_proves_nothing() {
    // cmp ecx,2 ; mov ecx,esi
    let (function, _) = switch(&[0x83, 0xf9, 0x02, 0x89, 0xf1]);
    assert!(recognize_jump_tables(&function).is_empty());
}

#[test]
fn a_bound_before_the_selector_extends_its_own_low_byte_proves_the_table() {
    // cmp cl,2 ; movzx ecx,cl  (Neptunia x Senran Kagura, module 11 at 0x14205ff5d:
    // `cmp cl,18; ja; movzx ecx,cl; lea rdx,[table]; ...; movsxd rcx,[rdx+rcx*4]`)
    let (function, arms) = switch(&[0x80, 0xf9, 0x02, 0x0f, 0xb6, 0xc9]);
    let tables = recognize_jump_tables(&function);
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].targets, arms);
    // cmp cl,2 ; movzx ecx,cx: the compare covers only part of what the copy reads
    let (function, _) = switch(&[0x80, 0xf9, 0x02, 0x0f, 0xb7, 0xc9]);
    assert!(
        recognize_jump_tables(&function).is_empty(),
        "cmp cl bounds nothing of a movzx from cx"
    );
}
