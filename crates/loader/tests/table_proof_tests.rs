#![allow(clippy::expect_used)]

mod support;

/// `code`, then a relative table at the next multiple of 4 whose entries are `targets` (offsets
/// in `code`); each offset in `leas` is a 7-byte `lea reg,[rip+table]` to point at it. Returns
/// the number of proven entries, all of them decoded, or None.
fn proven(mut code: Vec<u8>, leas: &[usize], targets: &[usize]) -> Option<usize> {
    while !code.len().is_multiple_of(4) {
        code.push(0xcc);
    }
    let table = code.len();
    for lea in leas {
        let displacement = (table - (lea + 7)) as i32;
        code[lea + 3..lea + 7].copy_from_slice(&displacement.to_le_bytes());
    }
    for target in targets {
        code.extend((*target as i32 - table as i32).to_le_bytes());
    }
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("proof.elf", &data).expect("parse");
    let analysis = loader::analysis::cfg::analyze_function(&image, &data, 0x1000).expect("cfg");
    let count = analysis.counts.jump_table_candidates as usize;
    let decoded = |target: &usize| {
        let address = 0x1000 + *target as u64;
        analysis.code_extents.contains_key(&address)
    };
    assert!(targets.iter().take(count).all(decoded));
    (count > 0).then_some(count)
}

/// lea rax,[rip+table]; movsxd rcx,[rax+rcx*4]; add rcx,rax; jmp rcx
const TAIL: [u8; 16] = [
    0x48, 0x8d, 0x05, 0, 0, 0, 0, 0x48, 0x63, 0x0c, 0x88, 0x48, 0x01, 0xc1, 0xff, 0xe1,
];

/// `code` and `TAIL`, then five `nop; ret` arms: what the five-entry table proves.
fn after(code: &[u8]) -> Option<usize> {
    let mut all = code.to_vec();
    let lea = all.len();
    all.extend(TAIL);
    let arms: Vec<usize> = (0..5).map(|arm| all.len() + arm * 2).collect();
    all.extend([0x90, 0xc3].repeat(5));
    proven(all, &[lea], &arms)
}

/// `cmp ecx,4; jne next; ret; next: jae out; ...; out` (GTA VI `0x148e6f68e`): the second branch
/// on the compare's flags is the one that bounds ecx, below 4.
#[test]
fn the_branch_that_bounds_the_selector_need_not_be_the_first() {
    // out is the first arm's ret
    let code = [0x83, 0xf9, 0x04, 0x75, 0x01, 0xc3, 0x73, 0x11];
    assert_eq!(after(&code), Some(4));
}

/// A compare made before ecx was overwritten bounds nothing; the one on the register copied
/// into it does (Burst Re:Newal `0x1401e9339`).
#[test]
fn a_compare_before_the_selector_was_overwritten_is_not_its_bound() {
    // cmp ecx,1; ja +23 (out); cmp edx,3; ja +18 (out); mov ecx,edx
    let code = [
        0x83, 0xf9, 0x01, 0x77, 0x18, 0x83, 0xfa, 0x03, 0x77, 0x13, 0x89, 0xd1,
    ];
    assert_eq!(after(&code), Some(4));
    // cmp ecx,1; ja out; mov ecx,edx: nothing bounds edx
    assert_eq!(after(&[0x83, 0xf9, 0x01, 0x77, 0x13, 0x89, 0xd1]), None);
}

/// Two switches on one value: `movzx edx,cl; cmp dl,0xb; ja ...; jmp r8`, and where the first
/// one's arms meet, `cmp cl,0xc; ja out` guards a table of 13 (GTA VI `0x14842f1ba`). The
/// nearest compare is the table's guard, not an older one on the selector itself.
#[test]
fn the_nearest_compare_bounds_the_selector_not_an_older_one() {
    // mov ecx,edx; cmp ecx,1; jbe next; nop; next: cmp edx,4; ja out (the first arm's ret)
    let code = [
        0x89, 0xd1, 0x83, 0xf9, 0x01, 0x76, 0x01, 0x90, 0x83, 0xfa, 0x04, 0x77, 0x11,
    ];
    assert_eq!(after(&code), Some(5));
}

/// `cmp ecx,3; jae in; ret; in:` leaves ecx at 3 or more (GTA VI `0x140cf7bcc`).
#[test]
fn a_branch_that_bounds_only_from_below_proves_nothing() {
    assert_eq!(after(&[0x83, 0xf9, 0x03, 0x73, 0x01, 0xc3]), None);
}

/// A masked selector is bounded by a compare of the same bits, not by its mask.
#[test]
fn a_masked_selector_is_bounded_by_a_compare_of_the_same_bits() {
    // mov edx,edi; and dl,3; cmp dl,3; je out; mov ecx,edi; and ecx,3 (libc, Burst Re:Newal
    // `0x14147465b`, with 7): the compare removes the last of the mask's four values
    let code = [
        0x89, 0xfa, 0x80, 0xe2, 0x03, 0x80, 0xfa, 0x03, 0x74, 0x16, 0x89, 0xf9, 0x83, 0xe1, 0x03,
    ];
    assert_eq!(after(&code), Some(3));
    // mov edx,ecx; and dl,0xf; cmp dl,2; ja out; and ecx,0xf (libc `0x14149fdc9`, with 0xc)
    let code = [
        0x89, 0xca, 0x80, 0xe2, 0x0f, 0x80, 0xfa, 0x02, 0x77, 0x14, 0x83, 0xe1, 0x0f,
    ];
    assert_eq!(after(&code), Some(3));
    // mov ecx,edi; and ecx,3: the table may end before the mask does
    assert_eq!(after(&[0x89, 0xf9, 0x83, 0xe1, 0x03]), None);
}

/// The base loaded once before a loop, more than 272 instructions below the jump and with a
/// `ret` in between (GTA VI `0x140436639`); with `second`, another path loads another table, so
/// no one base reaches the jump.
fn hoisted(second: bool) -> Option<usize> {
    let mut code = vec![0x48, 0x8d, 0x05, 0, 0, 0, 0];
    // test edi,edi; je +1 (over the ret); ret
    code.extend([0x85, 0xff, 0x74, 0x01, 0xc3]);
    code.extend(vec![0x90; 300]);
    if second {
        // test esi,esi; je +7; lea rax,[rip+0]
        code.extend([0x85, 0xf6, 0x74, 0x07, 0x48, 0x8d, 0x05, 0, 0, 0, 0]);
    }
    // cmp ecx,4; ja out; movsxd rcx,[rax+rcx*4]; add rcx,rax; jmp rcx
    code.extend([0x83, 0xf9, 0x04, 0x77, 0x0a]);
    code.extend(&TAIL[7..]);
    let arms: Vec<usize> = (0..5).map(|arm| code.len() + arm * 2).collect();
    code.extend([0x90, 0xc3].repeat(5));
    proven(code, &[0], &arms)
}

#[test]
fn a_base_loaded_far_before_the_jump_is_found_by_its_definition() {
    assert_eq!(hoisted(false), Some(5));
}

#[test]
fn two_bases_that_reach_one_jump_prove_neither() {
    assert_eq!(hoisted(true), None);
}

/// `lea rdx,[table]; mov rax,rdx` (Burst Re:Newal libSceFios2 `0x14123fdc8`).
#[test]
fn a_base_copied_from_another_register_is_found() {
    let mut code = vec![0x83, 0xf9, 0x04, 0x77, 0x14];
    let lea = code.len();
    code.extend([0x48, 0x8d, 0x15, 0, 0, 0, 0, 0x48, 0x89, 0xd0]);
    code.extend(&TAIL[7..]);
    let arms: Vec<usize> = (0..5).map(|arm| code.len() + arm * 2).collect();
    code.extend([0x90, 0xc3].repeat(5));
    assert_eq!(proven(code, &[lea], &arms), Some(5));
}
