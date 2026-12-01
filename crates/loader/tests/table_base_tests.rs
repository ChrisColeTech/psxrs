#![allow(clippy::expect_used)]

mod support;

/// A relative table whose base is loaded in one block and indexed in another, reached by an
/// unconditional jump (the shape of libc `printf`'s length-modifier switch in Neptunia x SK,
/// `0x14203ad35`):
/// `lea rax,[rip+table]; jmp dispatch; (a byte nothing reaches);
/// dispatch: cmp ecx,2; ja end; movsxd rcx,[rax+rcx*4]; add rcx,rax; jmp rcx`,
/// three `nop; ret` arms only the table reaches, and `end: ret`. With `with_base` false the
/// `lea` is replaced by a same-length `mov rax,rdi; nop...`, so nothing says where the table is.
fn switch(with_base: bool) -> (Vec<u8>, u64) {
    let mut code = if with_base {
        vec![0x48, 0x8d, 0x05, 0, 0, 0, 0]
    } else {
        vec![0x48, 0x89, 0xf8, 0x90, 0x90, 0x90, 0x90]
    };
    code.extend([0xeb, 0x01, 0xcc]);
    code.extend([0x83, 0xf9, 0x02, 0x77, 0x00]);
    let branch = code.len() - 2;
    code.extend([0x48, 0x63, 0x0c, 0x88, 0x48, 0x01, 0xc1, 0xff, 0xe1]);
    let arms: Vec<usize> = (0..3).map(|n| code.len() + n * 2).collect();
    code.extend([0x90, 0xc3, 0x90, 0xc3, 0x90, 0xc3]);
    code[branch + 1] = (code.len() - (branch + 2)) as u8;
    code.push(0xc3);
    while !code.len().is_multiple_of(4) {
        code.push(0xcc);
    }
    let table = code.len();
    if with_base {
        let displacement = (table - 7) as i32;
        code[3..7].copy_from_slice(&displacement.to_le_bytes());
    }
    for arm in &arms {
        code.extend((*arm as i32 - table as i32).to_le_bytes());
    }
    (code, 0x1000 + arms[0] as u64)
}

fn decoded(with_base: bool) -> (bool, bool) {
    let (code, first_arm) = switch(with_base);
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("switch.elf", &data).expect("parse");
    let analysis =
        loader::analysis::cfg::analyze_function(&image, &data, 0x1000).expect("analysis");
    let arms = (0..3).all(|arm| analysis.code_extents.contains_key(&(first_arm + arm * 2)));
    // The byte after the unconditional jump is reached by nothing and stays undecoded.
    (arms, analysis.code_extents.contains_key(&0x1009))
}

#[test]
fn a_table_whose_base_is_loaded_in_another_block_is_proven() {
    assert_eq!(decoded(true), (true, false));
}

#[test]
fn a_table_with_no_base_anywhere_is_not_guessed() {
    assert_eq!(decoded(false), (false, false));
}
