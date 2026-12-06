//! Image atomics of a 32-bit texel in a dispatch. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchSize, Error, Generation, Operation, ShaderBinary, ShaderRegisters,
    ShaderStage, TexelAtomic, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_mov_b32 v4, v0; v5, v1; v6, v2; v3, v0: each thread's place in a group, and data.
const MOVES: [u32; 4] = [0x7e08_0300, 0x7e0a_0301, 0x7e0c_0302, 0x7e06_0300];
/// image_atomic_umax v3, v[4:5], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_2D
const UMAX: [u32; 2] = [0xf05c_0108, 0x0000_0304];
/// v_mov_b32 v6, 0; v_mov_b32 v7, 0; image_atomic_or v3, v[6:7], s[0:7] dmask:0x1: every
/// thread combines texel (0, 0).
const OR_ONE_TEXEL: [u32; 4] = [0x7e0c_0280, 0x7e0e_0280, 0xf064_0108, 0x0000_0306];
/// A 2D T# (type 9 in word 3, bits 28 to 31).
const USER_DATA: [u32; 8] = [0, 0, 0, 0x9 << 28, 0, 0, 0, 0];
/// Eight user words, the group numbers and the thread numbers.
const RESOURCES_8: u32 = 0x1390;

fn compiled(words: &[u32]) -> Result<shader::DispatchModule, Error> {
    let words = [&MOVES[..], words, &[S_ENDPGM]].concat();
    let mut registers = ShaderRegisters::compute(USER_DATA.to_vec());
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES_8).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })
}

#[test]
fn an_atomic_maximum_compiles_and_passes_its_check() {
    let module = compiled(&UMAX).expect("compiles");
    let atomics: Vec<TexelAtomic> = (module.program().block.iter())
        .filter_map(|effect| match effect {
            Operation::AtomicTexel { op, .. } => Some(*op),
            _ => None,
        })
        .collect();
    assert_eq!(atomics, [TexelAtomic::UnsignedMax]);
    let size = DispatchSize::Groups([1, 1, 1]);
    let spirv = support::dispatch::run(&module, size, &USER_DATA, |it| it.spirv.to_vec());
    assert!(support::spirv_val(&spirv.expect("checked")), "spirv-val");
}

/// Atomics on one texel from every thread: no order changes what the texel ends as.
#[test]
fn atomics_of_many_threads_on_one_texel_pass_the_check() {
    let module = compiled(&OR_ONE_TEXEL).expect("compiles");
    let size = DispatchSize::Groups([2, 2, 1]);
    let spirv = support::dispatch::run(&module, size, &USER_DATA, |it| it.spirv.to_vec());
    assert!(support::spirv_val(&spirv.expect("checked")), "spirv-val");
}

/// image_atomic_umax v3, v[4:5], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_2D glc, then v_add_u32 v3,
/// 1, v3 and v_mov_b32 v6, v3: the texel each thread found is written to v3 and used.
#[test]
fn an_atomic_with_glc_returns_the_texel_it_found() {
    let words = [0xf05c_2108, 0x0000_0304, 0x4a06_0681, 0x7e0c_0303];
    let module = compiled(&words).expect("compiles");
    let results = (module.program().block.iter()).filter(|effect| {
        matches!(
            effect,
            Operation::AtomicTexel {
                result: Some(_),
                ..
            }
        )
    });
    assert_eq!(results.count(), 1);
    let size = DispatchSize::Groups([1, 1, 1]);
    let spirv = support::dispatch::run(&module, size, &USER_DATA, |it| it.spirv.to_vec());
    assert!(support::spirv_val(&spirv.expect("checked")), "spirv-val");
}

/// Swap, compare-swap (its two data words), increment and decrement: each stays atomic, and
/// any order of them is one the console may run (the lead's decision, 2026-12-05).
#[test]
fn atomics_whose_outcome_depends_on_the_order_pass_the_check() {
    for (words, op) in [
        // image_atomic_swap v3, v[4:5], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_2D glc
        ([0xf03c_2108, 0x0000_0304], Some(TexelAtomic::Swap)),
        // image_atomic_inc v3, v[4:5], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_2D
        ([0xf06c_0108, 0x0000_0304], Some(TexelAtomic::Increment)),
        // image_atomic_dec v3, v[4:5], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_2D glc
        ([0xf070_2108, 0x0000_0304], Some(TexelAtomic::Decrement)),
        // image_atomic_cmpswap v[2:3], v[4:5], s[0:7] dmask:0x3 dim:SQ_RSRC_IMG_2D glc
        ([0xf040_2308, 0x0000_0204], None),
    ] {
        let module = compiled(&words).expect("compiles");
        let found = (module.program().block.iter()).find_map(|effect| match effect {
            Operation::AtomicTexel { op, .. } => Some(*op),
            _ => None,
        });
        match (found.expect("an atomic"), op) {
            (TexelAtomic::CompareSwap { .. }, None) => {}
            (found, op) => assert_eq!(Some(found), op),
        }
        let size = DispatchSize::Groups([1, 1, 1]);
        let spirv = support::dispatch::run(&module, size, &USER_DATA, |it| it.spirv.to_vec());
        assert!(support::spirv_val(&spirv.expect("checked")), "spirv-val");
    }
}

#[test]
fn atomics_without_a_rule_are_refused_by_name() {
    // A 64-bit maximum.
    let error = compiled(&[0xf05c_0308, 0x0000_0204]).expect_err("refused");
    assert!(error.to_string().contains("a 64-bit atomic"), "{error}");
}
