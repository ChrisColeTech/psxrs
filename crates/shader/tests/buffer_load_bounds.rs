//! A buffer's bound in the module (`backend/spirv/draw_lengths.rs`, DEV5-FL): its length is
//! asked once, in the entry block, however many dwords are loaded, and each load is in a
//! block entered only inside the range, 0 outside it, with no select of the loaded value.
//! Encodings are `llvm-mc -mcpu=bonaire` output.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::Op;
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};
use support::{S_ENDPGM, bytes, export_x, smrd, v, vop1, vop2};

const V_MOV_B32: u32 = 385;
const V_ADD_F32: u32 = 259;
const S_BUFFER_LOAD_DWORD: u32 = 8;

/// Each instruction's opcode and operand words, in module order.
fn instructions(words: &[u32]) -> Vec<(u16, &[u32])> {
    let (mut found, mut at) = (Vec::new(), 5);
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        assert!(count > 0, "a zero-width instruction at word {at}");
        found.push((words[at] as u16, &words[at + 1..at + count]));
        at += count;
    }
    found
}

/// A vertex program that adds dwords 0x50 and 0x54 of the buffer at s[12:15] and exports
/// the sum.
fn two_loads() -> Vec<u32> {
    let mut words = vec![
        smrd(S_BUFFER_LOAD_DWORD, 16, 12, 0x50),
        smrd(S_BUFFER_LOAD_DWORD, 17, 12, 0x54),
        vop1(V_MOV_B32, 3, 16),
        vop1(V_MOV_B32, 4, 17),
        vop2(V_ADD_F32, 3, v(3), 4),
    ];
    words.extend_from_slice(&export_x(3));
    words.push(S_ENDPGM);
    let binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Vertex,
        code: bytes(&words),
        registers: ShaderRegisters::graphics(vec![0; 16], support::PERSPECTIVE_CENTER),
    };
    let compiled = compile(&binary).expect("compiles");
    assert_eq!(compiled.resources.buffers.len(), 1);
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    compiled.spirv
}

fn count(module: &[(u16, &[u32])], op: Op) -> usize {
    module.iter().filter(|it| it.0 == op as u16).count()
}

#[test]
fn a_buffer_loaded_twice_is_asked_its_length_once_before_any_branch() {
    let words = two_loads();
    let module = instructions(&words);
    assert_eq!(count(&module, Op::ArrayLength), 1);
    let place = |op: Op| module.iter().position(|it| it.0 == op as u16);
    let (length, branch) = (place(Op::ArrayLength), place(Op::BranchConditional));
    assert!(length < branch, "{length:?} {branch:?}");
    // Both loads are compared with that one length.
    let length = module[length.expect("asked")].1[1];
    let compares = module.iter().filter(|it| it.0 == Op::ULessThan as u16);
    let limits: Vec<u32> = compares.map(|it| it.1[3]).collect();
    assert_eq!(limits, [length, length]);
}

#[test]
fn a_load_is_in_a_block_entered_inside_the_range_and_reads_0_outside() {
    let words = two_loads();
    let module = instructions(&words);
    assert_eq!(
        count(&module, Op::Select),
        0,
        "no select of the index or value"
    );
    assert_eq!(count(&module, Op::BranchConditional), 2);
    assert_eq!(count(&module, Op::Phi), 2);
    let compares = module.iter().filter(|it| it.0 == Op::ULessThan as u16);
    let inside: Vec<u32> = compares.map(|it| it.1[1]).collect();
    let branches = module
        .iter()
        .filter(|it| it.0 == Op::BranchConditional as u16);
    let taken: Vec<(u32, u32)> = branches.map(|it| (it.1[0], it.1[1])).collect();
    assert_eq!(taken.iter().map(|it| it.0).collect::<Vec<_>>(), inside);
    // Each buffer load follows the label its compare branches to, and the phi after it
    // takes the load from that block and a constant from the block before.
    for (_, then) in taken {
        let label = module
            .iter()
            .position(|it| it.0 == Op::Label as u16 && it.1[0] == then);
        let label = label.expect("the block");
        let (chain, load, merge) = (module[label + 1], module[label + 2], module[label + 3]);
        assert_eq!(chain.0, Op::AccessChain as u16);
        assert_eq!((load.0, merge.0), (Op::Load as u16, Op::Branch as u16));
        let phi = module[label + 5];
        assert_eq!(phi.0, Op::Phi as u16);
        assert_eq!((phi.1[2], phi.1[3]), (load.1[1], then));
        let constants = module.iter().filter(|it| it.0 == Op::Constant as u16);
        let zeros: Vec<u32> = (constants.filter(|it| it.1[2] == 0).map(|it| it.1[1])).collect();
        assert!(zeros.contains(&phi.1[4]), "{phi:?} {zeros:?}");
    }
}
