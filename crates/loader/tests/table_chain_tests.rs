#![allow(clippy::expect_used)]

mod support;

/// A switch inside a switch's arm, indexed by a copy of the selector made before the first
/// jump (the shape of Neptunia x SK `0x1407879f0`: tables at `0x140787a2b` and `0x140787eb2`):
/// `cmp esi,2; ja end; mov eax,esi; lea rdi,[rip+outer]; movsxd rbx,[rdi+rax*4]; add rbx,rdi;
/// jmp rbx`, two `nop; ret` arms, and a third arm
/// `cmp esi,1; ja end; lea rsi,[rip+inner]; movsxd rax,[rsi+rax*4]; add rax,rsi; jmp rax`
/// with two `nop; ret` arms of its own, then `end: ret`. Only the outer table reaches the third
/// arm, and only on that path is rax known to be esi. With `rewritten` the third arm starts
/// with `add eax,1`, so its selector is no longer the compared value.
fn nested(rewritten: bool) -> (Vec<u8>, Vec<u64>) {
    let mut code = vec![0x83, 0xfe, 0x02, 0x77, 0x00, 0x89, 0xf0];
    let outer_lea = code.len();
    code.extend([0x48, 0x8d, 0x3d, 0, 0, 0, 0]);
    code.extend([0x48, 0x63, 0x1c, 0x87, 0x48, 0x01, 0xfb, 0xff, 0xe3]);
    let mut outer_arms = vec![code.len(), code.len() + 2];
    code.extend([0x90, 0xc3, 0x90, 0xc3]);
    outer_arms.push(code.len());
    if rewritten {
        code.extend([0x83, 0xc0, 0x01]);
    }
    code.extend([0x83, 0xfe, 0x01, 0x77, 0x00]);
    let inner_branch = code.len() - 2;
    let inner_lea = code.len();
    code.extend([0x48, 0x8d, 0x35, 0, 0, 0, 0]);
    code.extend([0x48, 0x63, 0x04, 0x86, 0x48, 0x01, 0xf0, 0xff, 0xe0]);
    let inner_arms = [code.len(), code.len() + 2];
    code.extend([0x90, 0xc3, 0x90, 0xc3]);
    let end = code.len();
    code.push(0xc3);
    code[4] = (end - 5) as u8;
    code[inner_branch + 1] = (end - (inner_branch + 2)) as u8;
    while !code.len().is_multiple_of(4) {
        code.push(0xcc);
    }
    for (lea, arms) in [(outer_lea, &outer_arms[..]), (inner_lea, &inner_arms[..])] {
        let table = code.len();
        let displacement = (table - (lea + 7)) as i32;
        code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
        for arm in arms {
            code.extend((*arm as i32 - table as i32).to_le_bytes());
        }
    }
    let arms = outer_arms.iter().chain(&inner_arms);
    let addresses = arms.map(|at| 0x1000 + *at as u64).collect();
    (code, addresses)
}

/// Which of the outer table's three arms and the inner table's two were decoded.
fn decoded(rewritten: bool) -> (bool, bool) {
    let (code, arms) = nested(rewritten);
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("nested.elf", &data).expect("parse");
    let analysis =
        loader::analysis::cfg::analyze_function(&image, &data, 0x1000).expect("analysis");
    let code = &analysis.code_extents;
    let all = |arms: &[u64]| arms.iter().all(|arm| code.contains_key(arm));
    (all(&arms[..3]), all(&arms[3..]))
}

#[test]
fn a_table_in_an_arm_is_bounded_by_the_path_through_the_first_table() {
    assert_eq!(decoded(false), (true, true));
}

#[test]
fn a_selector_rewritten_in_the_arm_bounds_nothing() {
    assert_eq!(decoded(true), (true, false));
}
