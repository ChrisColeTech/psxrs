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

/// No draw may race either: a vertex program's store is refused, and a gfx7 draw's pixel
/// program may store (docs/waves/M7.md §20), where a check of the places a dispatch makes
/// isn't needed.
#[test]
fn compile_refuses_a_store_in_every_stage() {
    // v_mov_b32 v0, s0; v_mov_b32 v1, s8.
    let words = [&[0x7e00_0200, 0x7e02_0208][..], &STORE].concat();
    for generation in [Generation::Gfx7, Generation::Gfx10] {
        let found = compile(&binary(generation, ShaderStage::Compute, &words));
        let error = found.expect_err("a store").to_string();
        assert!(error.contains("compile_dispatch"), "{generation}: {error}");
    }
    let vertex = binary(Generation::Gfx7, ShaderStage::Vertex, &words);
    let error = compile(&vertex).expect_err("a store").to_string();
    assert!(error.contains("compile_dispatch"), "vertex: {error}");
    let pixel = binary(Generation::Gfx7, ShaderStage::Pixel, &words);
    compile(&pixel).expect("a gfx7 draw's pixel program may store");
    let error = compile_dispatch(&pixel).expect_err("a draw").to_string();
    assert!(error.contains("only a compute program"), "{error}");
}

#[test]
fn only_forms_with_a_bounds_rule_compile_for_a_dispatch() {
    // A store with an index into a V# with no stride: gfx7 multiplies the index by 0
    // (`dispatch_records`), so every thread stores to the same dword: approved, with its
    // stores marked as ones that may meet (`unordered_stores`).
    let idxen = [&[OFFSET][..], &[0xe070_2000, 0x8000_0001]].concat();
    assert_eq!(unordered(&idxen), Ok(true), "idxen");
    // `addr64` has no bounds rule at all.
    let addr64 = [&[OFFSET][..], &[0xe070_8000, 0x8000_0001][..]].concat();
    let error = reason(dispatched(&addr64));
    assert!(error.contains("has no bounds rule"), "addr64: {error}");
    // `s_barrier` has a rule in gfx10's dispatches (`gfx10_shared`) and gfx7's now
    // (`translate/shared.rs` `signal`, docs/waves/W2c.md §2).
    let barrier = [OFFSET, 0xbf8a_0000];
    assert!(compile_dispatch(&binary(Generation::Gfx7, ShaderStage::Compute, &barrier)).is_ok());
    // gfx7's buffer atomics have a rule now (`translate/buffer_atomic.rs`), as gfx10's do.
    let atomic = [OFFSET, 0xe0c8_1000, 0x8000_0001];
    let binary_of = |generation| binary(generation, ShaderStage::Compute, &atomic);
    assert!(compile_dispatch(&binary_of(Generation::Gfx7)).is_ok());
    assert!(compile_dispatch(&binary_of(Generation::Gfx10)).is_ok());
    // Without LDS_SIZE, a data-share store has nothing to store to. `ds_append` has its own
    // rule now, against the Global Data Share (`tests/gds_append.rs`).
    for (name, words) in [
        ("ds_write_b32", &[0xd834_0000, 0x0000_0001][..]),
        ("ds_write_b32 gds", &[0xd836_0000, 0x0000_0001]),
    ] {
        for generation in [Generation::Gfx7, Generation::Gfx10] {
            let words = [&[OFFSET][..], words].concat();
            let found = compile_dispatch(&binary(generation, ShaderStage::Compute, &words));
            assert!(found.is_err(), "{generation} {name}");
        }
    }
}

#[test]
fn a_store_is_checked_by_its_address_when_the_numbers_place_it() {
    assert_eq!(dispatched(&[&[OFFSET][..], &LOAD, &STORE].concat()), Ok(()));
    // A store whose address only the lane knows (`v_mov_b32 v1, v0`, where v0 was loaded) is
    // emitted unchecked: several lanes may store the same dword and the console leaves it to
    // the last writer, the device's robust access dropping an out-of-range store (`raw_store`,
    // `dispatch_races.rs`).
    let loaded = [&[OFFSET][..], &LOAD, &[0x7e02_0300], &STORE].concat();
    assert_eq!(dispatched(&loaded), Ok(()));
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
    // after the store; s_add_i32 s16, s16, 1; s_cmp_lt_i32 s16, 4; s_cbranch_scc1 back. The
    // loop-carried address is not placed, so that store is emitted unchecked too.
    let turns = [
        &[OFFSET, 0xbe90_0380][..],
        &STORE,
        &[0x4a02_0284, 0x8110_8110, 0xbf04_8410, 0xbf85_fffa],
    ];
    assert_eq!(dispatched(&turns.concat()), Ok(()));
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

/// A load after a store through the same V# is kept where the dword it reads is provably
/// apart from the store's place (`model/dispatch_own_dwords.rs`, `translate/order.rs`); at
/// the store's own dword it is refused.
#[test]
fn a_load_at_a_dword_a_store_does_not_reach_is_kept() {
    // OFFSET: v1 = 4*tid. A store through s[0:3] at index * stride (8, `run_shaped`), a load
    // through the same V# (`off` dwords on), then a store of what it read through s[4:7], so
    // the load is live.
    let store = [0xe070_2000, 0x8000_0001];
    let use_it = [0xe070_2000, 0x8001_0201];
    let run = |load: [u32; 2]| -> Result<(), String> {
        let words = [&[OFFSET][..], &store, &load, &use_it].concat();
        let module = compile_dispatch(&binary(Generation::Gfx7, ShaderStage::Compute, &words))
            .map_err(|error| error.to_string())?;
        let size = DispatchSize::Groups([1; 3]);
        support::run_shaped(&module, size, &[0; USER_WORDS], (8, 3, 0x100), |_| ())
            .map_err(|error| error.to_string())
    };
    // Dword 1, apart from the store's dword 0.
    let found = run([0xe030_2004, 0x8000_0201]);
    assert_eq!(found, Ok(()), "{found:?}");
    let error = run([0xe030_2000, 0x8000_0201]).expect_err("the store's own dword");
    assert!(
        error.contains("stores to memory that binding 0 loads"),
        "{error}"
    );
}
