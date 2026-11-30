#![allow(clippy::expect_used)]

mod support;

use std::collections::BTreeSet;

/// `0x1000: call 0x1008; jmp 0x100c; ret` and `0x1008: nop x2; jmp 0x100c; ret` (the callee):
/// the caller's jump lands inside the callee, the shape of Neptunia x Senran Kagura's libc jump
/// from `0x423df` into `0x42442` (owned by `0x42410`), which dispatched to an address no lifted
/// function starts at. The target becomes a root; the callee's own jump to it is then a jump
/// to a function start, and no other address is added.
#[test]
fn a_jump_into_another_function_makes_its_target_a_root() {
    let code = [
        0xe8, 0x03, 0x00, 0x00, 0x00, // call 0x1008
        0xeb, 0x05, // jmp 0x100c
        0xc3, // ret
        0x90, 0x90, // nop; nop
        0xeb, 0x00, // jmp 0x100c
        0xc3, // ret
    ];
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("cross.elf", &data).expect("parse");
    let strong = loader::analysis::cfg::analyze_strong(&image, &data, &[0x1000]).expect("analysis");
    assert_eq!(strong.functions, BTreeSet::from([0x1000, 0x1008]));
    assert!(strong.code_extents.contains_key(&0x100c));
    let roots = loader::analysis::cross_jumps::split(
        &image,
        &data,
        &strong.functions,
        &strong.code_extents,
    )
    .expect("split");
    assert_eq!(roots, BTreeSet::from([0x1000, 0x1008, 0x100c]));
}

/// Jumps that stay inside their own function add nothing.
#[test]
fn jumps_inside_a_function_add_no_root() {
    let code = [
        0x31, 0xc0, // xor eax,eax
        0x74, 0x01, // je 0x1005
        0x90, // nop
        0xeb, 0x00, // jmp 0x1007
        0xc3, // ret
    ];
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("inside.elf", &data).expect("parse");
    let strong = loader::analysis::cfg::analyze_strong(&image, &data, &[0x1000]).expect("analysis");
    let roots = loader::analysis::cross_jumps::split(
        &image,
        &data,
        &strong.functions,
        &strong.code_extents,
    )
    .expect("split");
    assert_eq!(roots, BTreeSet::from([0x1000]));
}
