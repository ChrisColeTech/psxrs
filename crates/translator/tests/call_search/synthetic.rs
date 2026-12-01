//! The search on short functions, each at its own address.

use std::collections::{BTreeSet, HashMap};

use iced_x86::{Decoder, DecoderOptions, RflagsBits};

use crate::program::Code;
use crate::registers::{Exit, search};

const START: u64 = 0x1000;
const STEP: u64 = 0x100;

fn code(functions: &[&[u8]]) -> Code {
    let placed: Vec<_> = (START..).step_by(STEP as usize).zip(functions).collect();
    let instructions = placed
        .iter()
        .flat_map(|(ip, bytes)| Decoder::with_ip(64, bytes, *ip, DecoderOptions::NONE));
    let roots: BTreeSet<u64> = placed.iter().map(|(ip, _)| *ip).collect();
    let mut code = Code::new(instructions, roots.clone(), HashMap::new());
    code.entries = roots;
    code
}

fn exits(bytes: &[u8]) -> Vec<(Exit, Vec<usize>)> {
    let (exits, _) = search(&code(&[bytes]));
    let changed = |values: Vec<(usize, _)>| values.into_iter().map(|(r, _)| r).collect();
    exits
        .into_iter()
        .map(|((exit, ..), values)| (exit, changed(values)))
        .collect()
}

#[test]
fn a_function_that_restores_its_registers_is_clean() {
    let cases: [&[u8]; 6] = [
        // push rbp; mov rbp,rsp; push rbx; and rsp,-32; sub rsp,64; xor ebx,ebx;
        // lea rsp,[rbp-8]; pop rbx; pop rbp; ret
        &[
            0x55, 0x48, 0x89, 0xe5, 0x53, 0x48, 0x83, 0xe4, 0xe0, 0x48, 0x83, 0xec, 0x40, 0x31,
            0xdb, 0x48, 0x8d, 0x65, 0xf8, 0x5b, 0x5d, 0xc3,
        ],
        // mov [rsp-8],r12; xor r12d,r12d; mov r12,[rsp-8]; ret
        &[
            0x4c, 0x89, 0x64, 0x24, 0xf8, 0x45, 0x31, 0xe4, 0x4c, 0x8b, 0x64, 0x24, 0xf8, 0xc3,
        ],
        // mov rax,rbx; xor ebx,ebx; mov rbx,rax; ret
        &[0x48, 0x89, 0xd8, 0x31, 0xdb, 0x48, 0x89, 0xc3, 0xc3],
        // test edi,edi; je over; push rbx; xor ebx,ebx; pop rbx; over: ret
        &[0x85, 0xff, 0x74, 0x04, 0x53, 0x31, 0xdb, 0x5b, 0xc3],
        // push rbp; mov rbp,rsp; xor ebp,ebp is not here: sub rsp,16; leave; ret
        &[0x55, 0x48, 0x89, 0xe5, 0x48, 0x83, 0xec, 0x10, 0xc9, 0xc3],
        // push rbx; call rax; pop rbx; ret
        &[0x53, 0xff, 0xd0, 0x5b, 0xc3],
    ];
    for bytes in cases {
        assert_eq!(exits(bytes), [], "{bytes:x?}");
    }
}

#[test]
fn each_changed_register_is_found() {
    // xor r32,r32; ret, for each register
    let cases: [(&[u8], usize); 6] = [
        (&[0x31, 0xdb, 0xc3], 3),
        (&[0x31, 0xed, 0xc3], 5),
        (&[0x45, 0x31, 0xe4, 0xc3], 12),
        (&[0x45, 0x31, 0xed, 0xc3], 13),
        (&[0x45, 0x31, 0xf6, 0xc3], 14),
        (&[0x45, 0x31, 0xff, 0xc3], 15),
    ];
    for (bytes, register) in cases {
        assert_eq!(exits(bytes), [(Exit::Changed, vec![register])]);
    }
    let cases: [&[u8]; 4] = [
        // test edi,edi; je over; inc rbx; over: ret - on one path only
        &[0x85, 0xff, 0x74, 0x03, 0x48, 0xff, 0xc3, 0xc3],
        // push rbx; mov [rsp],rax; pop rbx; ret - the saved value is overwritten
        &[0x53, 0x48, 0x89, 0x04, 0x24, 0x5b, 0xc3],
        // push rbx; movups [rsp-8],xmm0; pop rbx; ret - half of a vector store overwrites it
        &[0x53, 0x0f, 0x11, 0x44, 0x24, 0xf8, 0x5b, 0xc3],
        // mov [rsp-8],rbx; call rax; mov rbx,[rsp-8]; ret - the callee may write below rsp
        &[
            0x48, 0x89, 0x5c, 0x24, 0xf8, 0xff, 0xd0, 0x48, 0x8b, 0x5c, 0x24, 0xf8, 0xc3,
        ],
    ];
    for bytes in cases {
        assert_eq!(exits(bytes), [(Exit::Changed, vec![3])], "{bytes:x?}");
    }
}

#[test]
fn what_is_not_decided_is_not_clean() {
    let kinds = |bytes: &[u8]| exits(bytes).into_iter().map(|e| e.0).collect::<Vec<_>>();
    // mov rsp,[rdi]; ret
    let switch = kinds(&[0x48, 0x8b, 0x27, 0xc3]);
    assert_eq!(switch, [Exit::ReturnElsewhere, Exit::StackSwitch]);
    // xchg rsp,rax; ret
    let switch = kinds(&[0x48, 0x94, 0xc3]);
    assert_eq!(switch, [Exit::ReturnElsewhere, Exit::StackSwitch]);
    // push rax; ret, and mov [rsp],rax; ret
    assert_eq!(kinds(&[0x50, 0xc3]), [Exit::ReturnElsewhere]);
    let loaded = kinds(&[0x48, 0x89, 0x04, 0x24, 0xc3]);
    assert_eq!(loaded, [Exit::ReturnElsewhere]);
    // mov rbx,[rdi]; jmp [rdi+8]
    let jump = kinds(&[0x48, 0x8b, 0x1f, 0xff, 0x67, 0x08]);
    assert_eq!(jump, [Exit::IndirectJump]);
    // inc rbx, then nothing lifted
    assert_eq!(kinds(&[0x48, 0xff, 0xc3]), [Exit::NotLifted]);
}

#[test]
fn a_split_function_is_followed_and_a_tail_jump_is_searched() {
    // push rbx; jmp 0x1100 / pop rbx; ret: the pieces are one function
    let pieces: [&[u8]; 2] = [&[0x53, 0xe9, 0xfa, 0, 0, 0], &[0x5b, 0xc3]];
    let mut split = code(&pieces);
    split.entries = BTreeSet::from([START]);
    assert!(search(&split).0.is_empty());
    // jmp 0x1100 / inc rbx; ret
    let pieces: [&[u8]; 2] = [&[0xe9, 0xfb, 0, 0, 0], &[0x48, 0xff, 0xc3, 0xc3]];
    let mut tail = code(&pieces);
    tail.entries = BTreeSet::from([START]);
    let found: Vec<_> = search(&tail).0.into_keys().collect();
    assert_eq!(found, [(Exit::Changed, START + STEP, START + STEP + 3)]);
}

#[test]
fn a_flag_read_after_a_call_is_found() {
    let reads = |bytes: &[u8]| {
        let code = code(&[bytes]);
        let (found, undecided) = crate::flags::reads(&code, START + 2);
        (found.into_values().fold(0, |all, f| all | f), undecided)
    };
    let cf = RflagsBits::CF;
    // call rax, then: sbb edx,edx; ret
    assert_eq!(reads(&[0xff, 0xd0, 0x19, 0xd2, 0xc3]), (cf, false));
    // test eax,eax; jb +0; ret
    assert_eq!(reads(&[0xff, 0xd0, 0x85, 0xc0, 0x72, 0, 0xc3]), (0, false));
    // inc eax (which keeps the carry); jb +0; ret
    assert_eq!(reads(&[0xff, 0xd0, 0xff, 0xc0, 0x72, 0, 0xc3]), (cf, false));
    // shl eax,cl (which may write nothing); jb +0; ret
    assert_eq!(reads(&[0xff, 0xd0, 0xd3, 0xe0, 0x72, 0, 0xc3]), (cf, false));
    // pushfq; ret
    assert_eq!(reads(&[0xff, 0xd0, 0x9c, 0xc3]).0, crate::flags::STATUS);
    // jmp rcx
    assert_eq!(reads(&[0xff, 0xd0, 0xff, 0xe1]), (0, true));
}
