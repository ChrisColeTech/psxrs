//! A gfx7 compute program's data-dependent buffer load, through a binding the module never
//! stores to: the device's robust access bounds it (`model/dispatch_races.rs` `raw_load`).
//! `llvm-mc -mcpu=bonaire` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use shader::{
    BoundMemory, DispatchMemory, DispatchSize, Generation, MemoryRange, OtherWork, ShaderBinary,
    ShaderRegisters, ShaderStage, Work, compile_dispatch,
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

/// The same load through a binding the module also stores to is kept too: the store and the
/// load are the console's read-modify-write, and the device's robust access bounds the load's
/// dword.
#[test]
fn a_data_dependent_load_through_a_stored_binding_is_kept() {
    let words = [&[OFFSET][..], &LOAD_A, &LOAD_B, &STORE_B].concat();
    let module = compile_dispatch(&binary(&words)).expect("compiles");
    let size = DispatchSize::Groups([1; 3]);
    assert_eq!(
        reason(support::run(&module, size, &[0; USER_WORDS], |_| ())),
        "accepted"
    );
}

/// v_lshlrev_b32 v2, 3, v0: the thread's place as a dword twice the store's step.
const WIDE: u32 = 0x3404_0083;
/// buffer_load_dword v3, v2, s[4:7], 0 offen: binding 1, thread-derived at thread * 8.
const LOAD_WIDE: [u32; 2] = [0xe030_1000, 0x8001_0302];

/// A load whose address the thread's numbers place but whose last thread steps past the
/// binding: the console reads 0 there, and the device's robust access bounds it, so the check
/// keeps it and marks the dispatch as needing `robustBufferAccess2` (`Store::robust`).
#[test]
fn a_placed_load_that_may_step_past_its_binding_is_kept_robust() {
    let words = [&[OFFSET, WIDE][..], &LOAD_WIDE, &STORE].concat();
    let module = compile_dispatch(&binary(&words)).expect("compiles");
    // The store through s[0:3] keeps 256 bytes, the load through s[4:7] 128, so the load at
    // thread * 8 steps past (to byte 508) and the store at thread * 4 stays in (byte 256).
    let mut user = [0_u32; USER_WORDS];
    let mut bindings = Vec::new();
    for (index, buffer) in module.resources().buffers.iter().enumerate() {
        assert!(buffer.location.hops.is_empty(), "{}", buffer.location);
        let register = usize::from(buffer.location.register);
        let records = if register == 0 { 64 } else { 32 };
        let address = 0x10_0000 * (index as u64 + 1);
        let descriptor = [address as u32, 4 << 16, records, 3 << 28];
        user[register..register + 4].copy_from_slice(&descriptor);
        bindings.push(BoundMemory {
            binding: buffer.binding,
            range: MemoryRange {
                address,
                bytes: 0x10_0000,
            },
        });
    }
    let none = || Work::Known(Vec::new());
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &OtherWork {
            same_queue: none(),
            other_queues: none(),
            gpu_copies: none(),
            cpu: none(),
        },
    };
    assert!(
        module
            .check(&dispatch, &mut |_| None)
            .expect("checked")
            .needs_robust(),
        "a load that steps past its binding needs the device's robust access"
    );
}
