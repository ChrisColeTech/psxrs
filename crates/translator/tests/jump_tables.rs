#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use translator::{EmitOptions, decode_instruction_extents, emit_chunks, recognize_jump_tables};

/// libc's switch shape (Estival `libc.prx` 0xfa77): the bounding `cmp` sits five instructions before
/// the `jmp`, ahead of `ja`, the table `lea`, the `movsxd` load and the `add`.
///   0x1000 cmp eax,2 / ja 0x1019 / lea rcx,[rip+0x34] (table 0x1040) / movsxd rax,[rcx+rax*4]
///   0x1010 add rax,rcx / jmp rax / 0x1015 nop;ret / 0x1017 nop;ret / 0x1019 nop;ret
fn image() -> Vec<u8> {
    let mut image = vec![0u8; 0x4c];
    let code = [
        0x83, 0xf8, 0x02, 0x77, 0x14, 0x48, 0x8d, 0x0d, 0x34, 0, 0, 0, 0x48, 0x63, 0x04, 0x81,
        0x48, 0x01, 0xc8, 0xff, 0xe0, 0x90, 0xc3, 0x90, 0xc3, 0x90, 0xc3,
    ];
    image[..code.len()].copy_from_slice(&code);
    for (slot, target) in [0x1015i32, 0x1017, 0x1019].into_iter().enumerate() {
        let entry = target - 0x1040;
        image[0x40 + slot * 4..0x44 + slot * 4].copy_from_slice(&entry.to_le_bytes());
    }
    image
}

fn function(bias: u64) -> translator::DecodedFunction {
    let image = image();
    let lengths = [3usize, 2, 7, 4, 3, 2, 1, 1, 1, 1, 1, 1];
    let mut at = 0usize;
    let extents: Vec<(u64, Vec<u8>)> = lengths
        .iter()
        .map(|length| {
            let extent = (0x1000 + at as u64, image[at..at + length].to_vec());
            at += length;
            extent
        })
        .collect();
    decode_instruction_extents("switch", 0x1000, &extents, bias)
        .unwrap()
        .with_image(0x1000 + bias, Arc::from(image))
}

#[test]
fn a_relative_table_bounded_five_instructions_back_is_recognized() {
    let tables = recognize_jump_tables(&function(0));
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].branch, 0x1013);
    assert_eq!(tables[0].targets, vec![0x1015, 0x1017, 0x1019]);
}

#[test]
fn the_table_is_read_at_the_relocated_address() {
    let bias = 0x1_4200_0000;
    let tables = recognize_jump_tables(&function(bias));
    assert_eq!(tables.len(), 1);
    assert_eq!(
        tables[0].targets,
        vec![bias + 0x1015, bias + 0x1017, bias + 0x1019]
    );
}

#[test]
fn extents_without_an_image_recognize_nothing() {
    let image = image();
    let extents = vec![(0x1000u64, image[..3].to_vec())];
    let bare = decode_instruction_extents("bare", 0x1000, &extents, 0).unwrap();
    assert!(recognize_jump_tables(&bare).is_empty());
}

#[test]
fn entries_sharing_a_target_become_one_case() {
    let mut function = function(0);
    let mut image = image();
    image[0x48..0x4c].copy_from_slice(&(0x1015i32 - 0x1040).to_le_bytes());
    function = function.with_image(0x1000, Arc::from(image));
    let c = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
    assert_eq!(c.matches("case 0x1015ull:").count(), 1, "{c}");
}

#[test]
fn the_switch_jumps_to_labels_and_dispatches_anything_else() {
    let c = &emit_chunks(&[function(0)], &EmitOptions::default()).unwrap()[0].c;
    assert!(c.contains("case 0x1015ull:goto L_1015;"), "{c}");
    assert!(c.contains("L_1019:;"), "{c}");
    assert!(c.contains("default:{"), "{c}");
    assert!(c.contains("c->dispatch_kind=3;"), "{c}");
}
