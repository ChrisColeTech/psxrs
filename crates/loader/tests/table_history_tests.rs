#![allow(clippy::expect_used)]

mod support;

/// A switch whose bounding `cmp`, table `lea`, `movsxd` load and `add` sit fourteen instructions
/// before `jmp r15` (the shape of Estival libc 0x571e7): the arms are reached only through the
/// table, so they are code only if the table is proven.
fn switch(fillers: usize) -> Vec<u8> {
    let mut code = vec![0x83, 0xf9, 0x02, 0x77, 0x00];
    let lea = code.len();
    code.extend([0x48, 0x8d, 0x35, 0, 0, 0, 0]);
    code.extend([0x4c, 0x63, 0x3c, 0x8e, 0x49, 0x01, 0xf7]);
    for _ in 0..fillers {
        code.extend([0x31, 0xff]);
    }
    code.extend([0x41, 0xff, 0xe7]);
    let arms: Vec<usize> = (0..3).map(|n| code.len() + n * 2).collect();
    code.extend([0x90, 0xc3, 0x90, 0xc3, 0x90, 0xc3]);
    let end = code.len();
    code.push(0xc3);
    code[4] = (end - 5) as u8;
    while code.len() % 4 != 0 {
        code.push(0xcc);
    }
    let table = code.len();
    let displacement = (table - (lea + 7)) as i32;
    code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
    for arm in arms {
        code.extend((arm as i32 - table as i32).to_le_bytes());
    }
    code
}

fn arms_decoded(fillers: usize) -> bool {
    let code = switch(fillers);
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("switch.elf", &data).expect("parse");
    let analysis =
        loader::analysis::cfg::analyze_function(&image, &data, 0x1000).expect("analysis");
    let first_arm = 0x1000 + 5 + 7 + 7 + fillers as u64 * 2 + 3;
    analysis.code_extents.contains_key(&first_arm)
}

#[test]
fn a_table_set_up_a_dozen_instructions_before_the_jump_is_proven() {
    assert!(arms_decoded(8));
}

#[test]
fn a_table_beyond_the_history_is_not_guessed() {
    assert!(!arms_decoded(20));
}
