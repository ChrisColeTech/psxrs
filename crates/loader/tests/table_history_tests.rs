#![allow(clippy::expect_used)]

mod support;

/// A switch whose bounding `cmp`, table `lea`, `movsxd` load and `add` sit fourteen instructions
/// before `jmp r15` (the shape of Estival libc 0x571e7): the arms are reached only through the
/// table, so they are code only if the table is proven.
fn switch(fillers: usize) -> Vec<u8> {
    let mut code = vec![0x83, 0xf9, 0x02, 0x0f, 0x87, 0, 0, 0, 0];
    let lea = code.len();
    code.extend([0x48, 0x8d, 0x35, 0, 0, 0, 0]);
    code.extend([0x4c, 0x63, 0x3c, 0x8e, 0x49, 0x01, 0xf7]);
    code.extend(vec![0x90; fillers]);
    code.extend([0x41, 0xff, 0xe7]);
    let arms: Vec<usize> = (0..3).map(|n| code.len() + n * 2).collect();
    code.extend([0x90, 0xc3, 0x90, 0xc3, 0x90, 0xc3]);
    let end = code.len();
    code.push(0xc3);
    code[5..9].copy_from_slice(&((end - 9) as i32).to_le_bytes());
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
    let first_arm = 0x1000 + 9 + 7 + 7 + fillers as u64 + 3;
    analysis.code_extents.contains_key(&first_arm)
}

#[test]
fn a_table_set_up_a_dozen_instructions_before_the_jump_is_proven() {
    assert!(arms_decoded(8));
}

/// GTA VI `0x14173dc97` and `0x145e670a4`: vector code scheduled between the load and the
/// jump, on one line of code, so the registers' last writes still prove the table.
#[test]
fn a_table_loaded_a_hundred_instructions_before_the_jump_is_proven() {
    assert!(arms_decoded(20));
    assert!(arms_decoded(100));
}

#[test]
fn a_table_beyond_the_history_is_not_guessed() {
    assert!(!arms_decoded(140));
}

/// The shape of Estival `0x1404601e9`: `cmp rcx,2` (or `cmp ecx,2`), then either
/// `jbe in_range; ret` (the in-range path is the branch's *taken* edge) or `ja end` (the
/// fall-through), then `lea rax,[rip+table] / movsxd rcx,[rax+rcx*4] / add rcx,rax / jmp rcx`,
/// three `nop; ret` arms reached only through the table, and the out-of-range `end: ret`.
fn bounded_switch_arms_decoded(wide: bool, taken: bool) -> bool {
    let compare = if wide {
        vec![0x48, 0x83, 0xf9, 0x02]
    } else {
        vec![0x83, 0xf9, 0x02]
    };
    // lea rax,[rip+table] / movsxd rcx,[rax+rcx*4] / add rcx,rax / jmp rcx
    let tail = [0x48, 0x63, 0x0c, 0x88, 0x48, 0x01, 0xc1, 0xff, 0xe1];
    switch_arms_decoded(compare, taken, [0x48, 0x8d, 0x05], tail)
}

/// The switch with its own compare, `lea` opcode bytes and load/add/jump tail.
fn switch_arms_decoded(compare: Vec<u8>, taken: bool, lea_op: [u8; 3], tail: [u8; 9]) -> bool {
    let mut code = compare;
    let branch = code.len();
    if taken {
        code.extend([0x76, 0x01, 0xc3]);
    } else {
        code.extend([0x77, 0x00]);
    }
    let lea = code.len();
    code.extend(lea_op);
    code.extend([0, 0, 0, 0]);
    code.extend(tail);
    let arms: Vec<usize> = (0..3).map(|n| code.len() + n * 2).collect();
    code.extend([0x90, 0xc3, 0x90, 0xc3, 0x90, 0xc3]);
    if !taken {
        code[branch + 1] = (code.len() - (branch + 2)) as u8;
    }
    code.push(0xc3);
    while !code.len().is_multiple_of(4) {
        code.push(0xcc);
    }
    let table = code.len();
    let displacement = (table - (lea + 7)) as i32;
    code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
    for arm in &arms {
        code.extend((*arm as i32 - table as i32).to_le_bytes());
    }
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("bounded.elf", &data).expect("parse");
    let analysis =
        loader::analysis::cfg::analyze_function(&image, &data, 0x1000).expect("analysis");
    arms.iter()
        .all(|arm| analysis.code_extents.contains_key(&(0x1000 + *arm as u64)))
}

#[test]
fn a_bound_on_the_taken_edge_proves_the_table() {
    assert!(bounded_switch_arms_decoded(false, true));
}

/// libc memcpy's shape (Peach Beach Splash `0x14154c0d5`): `cmp rdx,2; ja end; lea rcx,[table];
/// movsxd rdx,[rcx+rdx*4]; add rcx,rdx; jmp rcx`: the jump register holds the table base.
#[test]
fn a_table_added_to_its_base_register_is_proven() {
    let compare = vec![0x48, 0x83, 0xfa, 0x02];
    let tail = [0x48, 0x63, 0x14, 0x91, 0x48, 0x01, 0xd1, 0xff, 0xe1];
    assert!(switch_arms_decoded(
        compare,
        false,
        [0x48, 0x8d, 0x0d],
        tail
    ));
}

#[test]
fn a_sixty_four_bit_bound_proves_the_table() {
    assert!(bounded_switch_arms_decoded(true, false));
    assert!(bounded_switch_arms_decoded(true, true));
}
