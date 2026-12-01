#![allow(clippy::unwrap_used)]

use translator::{
    DecodedFunction, EmitOptions, JumpTable, decode_function_in_image, emit_chunks, leaving_targets,
};

/// `cmp ecx,1; ja end; lea rax,[table]; movsxd rcx,[rax+rcx*4]; add rcx,rax; jmp rcx`, two
/// `ret` arms, `end: ret`, and the table at 0x1020: a switch this crate recognises by itself.
fn switch() -> DecodedFunction {
    let mut image = vec![0x83, 0xf9, 0x01, 0x77, 0x12];
    image.extend([0x48, 0x8d, 0x05, 0x14, 0, 0, 0]);
    image.extend([0x48, 0x63, 0x0c, 0x88, 0x48, 0x01, 0xc1, 0xff, 0xe1]);
    image.extend([0xc3, 0xc3, 0xc3]);
    image.resize(0x20, 0xcc);
    for arm in [0x15i32, 0x16] {
        image.extend((arm - 0x20).to_le_bytes());
    }
    decode_function_in_image("switch", &image, 0x1000, 0x1000, 0x1018)
        .unwrap()
        .with_image(0x1000, image.into())
}

fn emitted(function: DecodedFunction) -> String {
    emit_chunks(&[function], &EmitOptions::default()).unwrap()[0]
        .c
        .clone()
}

#[test]
fn without_given_tables_the_function_is_searched() {
    let function = switch();
    assert_eq!(function.jump_tables()[0].targets, [0x1015, 0x1016]);
    assert!(emitted(function).contains("case 0x1015ull:goto L_1015;"));
}

#[test]
fn given_tables_are_the_only_ones() {
    assert!(!emitted(switch().with_tables(Vec::new())).contains("case 0x"));
    let table = JumpTable {
        branch: 0x1013,
        table: 0x1020,
        targets: vec![0x1016, 0x5000, 0x5000],
    };
    let function = switch().with_tables(vec![table]);
    assert_eq!(leaving_targets(&function), [0x5000]);
    let c = emitted(function);
    assert!(c.contains("case 0x1016ull:goto L_1016;"));
    assert!(c.contains("case 0x5000ull:"));
    assert!(!c.contains("case 0x1015ull:"));
}
