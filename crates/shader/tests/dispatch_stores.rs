//! Which storing programs compile, and when two threads' stores are apart. `llvm-mc`
//! assembled the words (`-mcpu=bonaire`, and `-mcpu=gfx1013` for the places).
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use shader::{
    DispatchEntry, DispatchSize, Error, Generation, MemoryRange, ShaderBinary, ShaderRegisters,
    ShaderStage, compile, compile_dispatch,
};

/// v_lshlrev_b32 v1, 2, v0
const OFFSET: u32 = 0x3402_0082;
/// buffer_store_dword v0, v1, s[0:3], 0 offen
const STORE: [u32; 2] = [0xe070_1000, 0x8000_0001];
/// buffer_load_dword v0, v1, s[4:7], 0 offen
const LOAD: [u32; 2] = [0xe030_1000, 0x8001_0001];
const USER_WORDS: usize = 12;

fn binary(generation: Generation, stage: ShaderStage, words: &[u32]) -> ShaderBinary {
    let words = words.iter().chain(&[0xbf81_0000]);
    let mut registers = ShaderRegisters::compute(vec![0; USER_WORDS]);
    registers.ps_input_enable = 1 << 1;
    ShaderBinary {
        generation,
        stage,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Checks one group of 64 threads of a gfx7 program.
fn dispatched(words: &[u32]) -> Result<(), Error> {
    let module = compile_dispatch(&binary(Generation::Gfx7, ShaderStage::Compute, words))?;
    let size = DispatchSize::Groups([1; 3]);
    support::run(&module, size, &[0; USER_WORDS], |_| ())
}

/// Whether the stores of one group of 64 threads of a gfx7 program may meet, once approved.
fn unordered(words: &[u32]) -> Result<bool, Error> {
    let module = compile_dispatch(&binary(Generation::Gfx7, ShaderStage::Compute, words))?;
    let size = DispatchSize::Groups([1; 3]);
    support::run(&module, size, &[0; USER_WORDS], |inputs| {
        inputs.unordered_stores
    })
}

fn reason(result: Result<(), Error>) -> String {
    result.map_or_else(|error| error.to_string(), |()| "accepted".into())
}

/// No draw may race either, and a draw has no check.
#[test]
fn compile_refuses_a_store_in_every_stage() {
    // v_mov_b32 v0, s0; v_mov_b32 v1, s8.
    let words = [&[0x7e00_0200, 0x7e02_0208][..], &STORE].concat();
    for generation in [Generation::Gfx7, Generation::Gfx10] {
        let found = compile(&binary(generation, ShaderStage::Compute, &words));
        let error = found.expect_err("a store").to_string();
        assert!(error.contains("compile_dispatch"), "{generation}: {error}");
    }
    for stage in [ShaderStage::Vertex, ShaderStage::Pixel] {
        let binary = binary(Generation::Gfx7, stage, &words);
        let error = compile(&binary).expect_err("a store").to_string();
        assert!(error.contains("compile_dispatch"), "{stage:?}: {error}");
        let error = compile_dispatch(&binary).expect_err("a draw").to_string();
        assert!(error.contains("only a compute program"), "{error}");
    }
}

#[test]
fn only_forms_with_a_bounds_rule_compile_for_a_dispatch() {
    // An index compiles: the check needs a V# with a stride for it (`dispatch_records`).
    let idxen = [&[OFFSET][..], &[0xe070_2000, 0x8000_0001]].concat();
    let error = reason(dispatched(&idxen));
    assert!(
        error.contains("an index into a V# with no stride"),
        "idxen: {error}"
    );
    for (name, words) in [
        ("buffer_store_dword addr64", [0xe070_8000, 0x8000_0001]),
        ("tbuffer_load_format_x", [0xeba0_1000, 0x8001_0001]),
    ] {
        let words = [&[OFFSET][..], &words].concat();
        let error = reason(dispatched(&words));
        assert!(error.contains("has no bounds rule"), "{name}: {error}");
    }
    // gfx10's `s_barrier` has a rule (`gfx10_shared`); gfx7's doesn't.
    let barrier = [OFFSET, 0xbf8a_0000];
    assert!(compile_dispatch(&binary(Generation::Gfx7, ShaderStage::Compute, &barrier)).is_err());
    // gfx10's buffer atomics have a rule (`gfx10_buffer_atomics`); gfx7's don't.
    let atomic = [OFFSET, 0xe0c8_1000, 0x8000_0001];
    let binary_of = |generation| binary(generation, ShaderStage::Compute, &atomic);
    assert!(compile_dispatch(&binary_of(Generation::Gfx7)).is_err());
    assert!(compile_dispatch(&binary_of(Generation::Gfx10)).is_ok());
    // Without LDS_SIZE, a data-share store has nothing to store to.
    for (name, words) in [
        ("ds_write_b32", &[0xd834_0000, 0x0000_0001][..]),
        ("ds_write_b32 gds", &[0xd836_0000, 0x0000_0001]),
        ("ds_append gds", &[0xd8fa_0000, 0]),
    ] {
        for generation in [Generation::Gfx7, Generation::Gfx10] {
            let words = [&[OFFSET][..], words].concat();
            let found = compile_dispatch(&binary(generation, ShaderStage::Compute, &words));
            assert!(found.is_err(), "{generation} {name}");
        }
    }
}

#[test]
fn a_store_needs_an_address_made_from_the_threads_numbers() {
    assert_eq!(dispatched(&[&[OFFSET][..], &LOAD, &STORE].concat()), Ok(()));
    // v_mov_b32 v1, v0, where v0 was loaded.
    let loaded = [&[OFFSET][..], &LOAD, &[0x7e02_0300], &STORE].concat();
    let error = reason(dispatched(&loaded));
    assert!(error.contains("needs more than"), "{error}");
    // Every thread stores to the same dword (v_mov_b32 v1, s8): the console leaves their order
    // open too, so the dispatch is approved and says its stores may meet.
    let same = [&[0x7e02_0208][..], &STORE].concat();
    assert_eq!(unordered(&same), Ok(true));
    assert_eq!(unordered(&[&[OFFSET][..], &STORE].concat()), Ok(false));
    // The thread's number, with no factor: v_mov_b32 v1, v0.
    let close = [&[0x7e02_0300][..], &STORE].concat();
    let error = reason(dispatched(&close));
    assert!(error.contains("isn't at a whole dword"), "{error}");
    // buffer_store_dword v0, v1, s[0:3], 4 offen: the next thread's dword.
    let next = [&[OFFSET][..], &STORE, &[0xe070_1000, 0x8400_0001]].concat();
    assert_eq!(unordered(&next), Ok(true));
    // In a loop, the address changes with each turn: s_mov_b32 s16, 0; v_add_i32 v1, 4, v1
    // after the store; s_add_i32 s16, s16, 1; s_cmp_lt_i32 s16, 4; s_cbranch_scc1 back.
    let turns = [
        &[OFFSET, 0xbe90_0380][..],
        &STORE,
        &[0x4a02_0284, 0x8110_8110, 0xbf04_8410, 0xbf85_fffa],
    ];
    let error = reason(dispatched(&turns.concat()));
    assert!(error.contains("needs more than"), "{error}");
}

/// A dword is the smallest thing a module can read or write.
#[test]
fn ranges_that_share_a_dword_overlap() {
    let range = |(address, bytes)| MemoryRange { address, bytes };
    for (first, second, expected) in [
        ((0x100, 1), (0x103, 1), true),
        ((0x100, 4), (0x104, 4), false),
        ((0x100, 5), (0x104, 1), true),
        ((0x100, 0), (0x100, 4), false),
        // It passes the last address, so it could be anywhere.
        ((u64::MAX, 2), (0x100, 4), true),
    ] {
        let (first, second) = (range(first), range(second));
        assert_eq!(first.overlaps(second), expected, "{first}, {second}");
        assert_eq!(second.overlaps(first), expected, "{second}, {first}");
    }
}

/// Threads of 4 x 2 x 2 groups store at 4 (x + 16 y + 128 z), where x, y and z are their
/// places in the dispatch. `crates/gpu/tests/gfx10_dispatch.rs` runs the same addresses.
#[test]
fn each_axis_must_step_over_everything_the_smaller_ones_reach() {
    let words = [
        0xd746_0003, // v_lshl_add_u32 v3, s4, 2, v0
        0x0401_0404,
        0xd746_0004, // v_lshl_add_u32 v4, s5, 1, v1
        0x0405_0205,
        0xd746_0005, // v_lshl_add_u32 v5, s6, 1, v2
        0x0409_0206,
        0xd746_0006, // v_lshl_add_u32 v6, v4, 4, v3
        0x040d_0904,
        0xd746_0006, // v_lshl_add_u32 v6, v5, 7, v6
        0x0419_0f05,
        0x3402_0c82, // v_lshlrev_b32 v1, 2, v6
        0xe070_1000, // buffer_store_dword v0, v1, s[0:3], 0 offen
        0x8000_0001,
    ];
    let mut binary = binary(Generation::Gfx10, ShaderStage::Compute, &words);
    binary.registers.user_sgprs = vec![0; 4];
    binary.registers.workgroup_size = [4, 2, 2];
    binary.registers.dispatch =
        Some(DispatchEntry::of(Generation::Gfx10, 0x1388).expect("an entry state"));
    let module = compile_dispatch(&binary).expect("compiles");
    let check = |groups| {
        let size = DispatchSize::Groups(groups);
        support::run(&module, size, &[0; 4], |inputs| inputs.unordered_stores)
    };
    for groups in [[1; 3], [4; 3], [4, 4, 1], [2, 1, 4]] {
        assert_eq!(check(groups), Ok(false), "{groups:?}");
    }
    // Five groups on x reach the next row, and five on y the next slice: threads store to one
    // place, in an order the console leaves open, which the approval reports.
    for groups in [[5, 2, 1], [1, 5, 2]] {
        assert_eq!(check(groups), Ok(true), "{groups:?}");
    }
    let error = check([4, 4, 5]).expect_err("out of range").to_string();
    assert!(error.contains("out of range"), "{error}");
}
