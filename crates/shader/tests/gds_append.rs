//! A gfx7 compute program's `ds_append`: the Global Data Share counter
//! (`translate/gds.rs`). `llvm-mc -mcpu=bonaire` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use shader::{
    DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

const USER_WORDS: usize = 16;

/// `s_mov_b32 m0, s14` (one word) then `ds_append v0, gds, offset 12` (`m0` is 0, dword 3).
/// `llvm-mc -mcpu=bonaire` assembled them; the `ds` is the two words.
const M0: u32 = 0xbefc_030e;
const APPEND: [u32; 2] = [0xd8fa_000c, 0];

fn binary(words: &[u32]) -> ShaderBinary {
    let words = words.iter().chain(&[0xbf81_0000]);
    let mut registers = ShaderRegisters::compute(vec![0; USER_WORDS]);
    registers.workgroup_size = [64, 1, 1];
    registers.wave_size = 64;
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// A `ds_append` compiles, gives the module a Global Data Share binding, and checks: the
/// dispatch's own atomic needs no place in guest memory.
#[test]
fn a_ds_append_compiles_and_checks_with_a_gds_binding() {
    let words = [M0, APPEND[0], APPEND[1]];
    let module = compile_dispatch(&binary(&words)).expect("ds_append compiles");
    let uses_gds = module
        .program()
        .block
        .iter()
        .any(|op| matches!(op, shader::Operation::Shared { gds: true, .. }));
    assert!(
        module.resources().gds_binding(uses_gds).is_some(),
        "the module must bind the Global Data Share"
    );
    let size = DispatchSize::Groups([1; 3]);
    support::run(&module, size, &[0; USER_WORDS], |_| ()).expect("the dispatch checks");
}

/// The module's words: the GDS variable is a storage buffer with an atomic add on it.
#[test]
fn the_words_hold_a_storage_buffer_atomic_add() {
    let words = [M0, APPEND[0], APPEND[1]];
    let module = compile_dispatch(&binary(&words)).expect("ds_append compiles");
    let spirv = support::spirv(&module, &[0; USER_WORDS]);
    // `OpAtomicIAdd` is 234; walk the instructions from the 5-word header.
    let mut at = 5;
    let mut atomic = false;
    while at < spirv.len() {
        let (opcode, length) = (spirv[at] & 0xffff, (spirv[at] >> 16) as usize);
        if opcode == 234 {
            atomic = true;
        }
        at += length;
    }
    assert!(
        atomic,
        "the append must be an atomic add on the Global Data Share"
    );
}
