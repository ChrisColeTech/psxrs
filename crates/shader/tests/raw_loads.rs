//! A gfx7 compute program's data-dependent buffer load, through a binding the module never
//! stores to: the device's robust access bounds it (`model/dispatch_races.rs` `raw_load`).
//! `llvm-mc -mcpu=bonaire` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use shader::{
    DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

const USER_WORDS: usize = 12;

/// v_lshlrev_b32 v1, 2, v0.
const OFFSET: u32 = 0x3402_0082;
/// buffer_load_dword v2, v1, s[4:7], 0 offen: binding 1, thread-derived.
const LOAD_A: [u32; 2] = [0xe030_1000, 0x8001_0201];
/// buffer_load_dword v3, v2, s[4:7], 0 offen: binding 1, the address is loaded.
const LOAD_B: [u32; 2] = [0xe030_1000, 0x8001_0302];
/// buffer_store_dword v3, v1, s[0:3], 0 offen: binding 0, thread-derived.
const STORE: [u32; 2] = [0xe070_1000, 0x8000_0301];
/// buffer_store_dword v3, v1, s[4:7], 0 offen: binding 1 too.
const STORE_B: [u32; 2] = [0xe070_1000, 0x8001_0301];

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

fn reason(result: Result<(), shader::Error>) -> String {
    result.map_or_else(|error| error.to_string(), |()| "accepted".into())
}

/// A load whose address a value loaded through the same binding gave, through a binding the
/// module never stores to: kept as a raw, runtime-indexed access that needs the device's
/// robust access (where the same load through a stored binding was refused before).
#[test]
fn a_data_dependent_load_through_an_unstored_binding_is_kept() {
    let words = [&[OFFSET][..], &LOAD_A, &LOAD_B, &STORE].concat();
    let module = compile_dispatch(&binary(&words)).expect("compiles");
    let size = DispatchSize::Groups([1; 3]);
    assert_eq!(
        reason(support::run(&module, size, &[0; USER_WORDS], |_| ())),
        "accepted"
    );
    assert!(
        support::needs_robust(&module, size, &[0; USER_WORDS]).expect("checked"),
        "a kept raw load needs the device's robust access"
    );
}

/// The same load through a binding the module *does* store to is still refused: a store could
/// race it, and the device's robustness does not help there.
#[test]
fn a_data_dependent_load_through_a_stored_binding_is_refused() {
    let words = [&[OFFSET][..], &LOAD_A, &LOAD_B, &STORE_B].concat();
    let module = compile_dispatch(&binary(&words)).expect("compiles");
    let size = DispatchSize::Groups([1; 3]);
    let error = reason(support::run(&module, size, &[0; USER_WORDS], |_| ()));
    assert!(error.contains("needs more than"), "{error}");
}
