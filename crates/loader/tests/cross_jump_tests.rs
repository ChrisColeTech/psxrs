#![allow(clippy::expect_used)]

mod support;

use std::collections::BTreeSet;

use loader::analysis::cfg::Analysis;
use loader::analysis::cross_jumps::Jumps;
use loader::model::ElfImage;

fn split(image: &ElfImage, data: &[u8], strong: &Analysis) -> BTreeSet<u64> {
    let code = &strong.code_extents;
    let jumps = Jumps::new(image, data, code, &strong.tables).expect("jumps");
    jumps.split(image, &strong.functions, code)
}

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
    let roots = split(&image, &data, &strong);
    assert_eq!(roots, BTreeSet::from([0x1000, 0x1008, 0x100c]));
}

/// `0x1000: call 0x101c; cmp ecx,1; ja 0x101a; lea rax,[table]; movsxd rcx,[rax+rcx*4];
/// add rcx,rax; jmp rcx; ret` and `0x101c: nop; nop; ret` (the callee): the second case of the
/// switch is in the callee's body (GTA VI `0x1403a7fbe`: a case in a cold part), so it needs a
/// function of its own.
#[test]
fn a_switch_case_in_another_function_makes_its_target_a_root() {
    let mut code = vec![0xe8, 0x17, 0, 0, 0, 0x83, 0xf9, 0x01, 0x77, 0x10];
    code.extend([0x48, 0x8d, 0x05, 0x0f, 0, 0, 0]);
    code.extend([0x48, 0x63, 0x0c, 0x88, 0x48, 0x01, 0xc1, 0xff, 0xe1, 0xc3]);
    code.extend([0xcc, 0x90, 0x90, 0xc3, 0xcc]);
    assert_eq!((code.len(), code[0x1c]), (0x20, 0x90));
    // the table at 0x1020: the `ret` at 0x101a, and the callee's second nop at 0x101d
    code.extend((-6i32).to_le_bytes());
    code.extend((-3i32).to_le_bytes());
    let data = support::elf(0xfe10, &code, false);
    let image = loader::formats::parse("case.elf", &data).expect("parse");
    let strong = loader::analysis::cfg::analyze_strong(&image, &data, &[0x1000]).expect("analysis");
    assert!(strong.code_extents.contains_key(&0x101d));
    assert_eq!(
        split(&image, &data, &strong),
        BTreeSet::from([0x1000, 0x101c, 0x101d])
    );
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
    let roots = split(&image, &data, &strong);
    assert_eq!(roots, BTreeSet::from([0x1000]));
}
