//! A formatted load in a dispatch (`dispatch_fetched.rs`): each thread loads element v0 of the
//! V# in s[4:7] with `buffer_load_format_x` and stores it to its own dword through s[0:3].
//! The dispatch's memory gives the load the bytes it can reach; the check puts the load's
//! words in the block, hands the load to the run, and refuses a V# of another shape than the
//! module's, a store over the loaded bytes, and memory that isn't what the load reads.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    BoundMemory, BufferShape, DispatchEntry, DispatchMemory, DispatchSize, Generation, MemoryRange,
    ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

const PROGRAM: [u32; 7] = [
    0xe000_2000, // buffer_load_format_x v1, v0, s[4:7], 0 idxen
    0x8001_0100,
    0x3422_0082, // v_lshlrev_b32 v17, 2, v0
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v1, v17, s[0:3], 0 offen
    0x8000_0111,
    0xbf81_0000, // s_endpgm
];
const RAW: u32 = 3 << 28;
const STORES: u32 = 0x10_0000;
const LOADED: u32 = 0x20_0000;
/// 64 records of 4 bytes, 32-bit floats, x from memory (range check 1).
const V_SHARP: [u32; 4] = [LOADED, 4 << 16, 64, 1 << 28 | 77 << 12 | 0xfac];

fn binary(shape: [u32; 4]) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(vec![0; 8]);
    registers.workgroup_size = [64, 1, 1];
    registers.wave_size = 32;
    let entry = DispatchEntry::of(Generation::Gfx10, 0x90);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    registers.buffer_shapes = vec![BufferShape::of(shape).expect("a shape")];
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: PROGRAM.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Checks the dispatch with the stores at `stores`, the module compiled for `shape`, and the
/// memory `buffer_memory` gives, `changed` by the caller; the run's word block and memory.
fn check(
    stores: u32,
    shape: [u32; 4],
    changed: impl Fn(&mut Vec<BoundMemory>),
) -> Result<(Vec<u32>, Vec<BoundMemory>), String> {
    let module = compile_dispatch(&binary(shape)).unwrap_or_else(|e| panic!("{e}"));
    let user = [
        stores, 0, 256, RAW, V_SHARP[0], V_SHARP[1], V_SHARP[2], V_SHARP[3],
    ];
    let mut nothing = |_| None;
    let mut bindings = module
        .buffer_memory(&user, &mut nothing)
        .map_err(|e| e.to_string())?;
    changed(&mut bindings);
    let others = support::dispatch::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    let checked = module
        .check(&dispatch, &mut nothing)
        .map_err(|e| e.to_string())?;
    Ok(checked.run(|inputs| {
        let [(binding, load)] = inputs.fetched.as_slice() else {
            panic!("{:?}", inputs.fetched);
        };
        assert_eq!(load.descriptor, V_SHARP);
        assert_eq!(*binding, module.resources().fetched[0].binding);
        (inputs.words.clone(), inputs.memory.clone())
    }))
}

#[test]
fn a_formatted_load_in_a_dispatch_gets_its_bytes_and_words() {
    let (words, memory) = check(STORES, V_SHARP, |_| {}).unwrap_or_else(|e| panic!("{e}"));
    let module = compile_dispatch(&binary(V_SHARP)).unwrap_or_else(|e| panic!("{e}"));
    let planned = &module.resources().fetched[0];
    let first = planned.first_word as usize;
    assert_eq!(words[first..first + 3], [0, 4, 64]);
    // From the V#'s address, every record and what a load past the last one can reach.
    let bound = memory.iter().find(|it| it.binding == planned.binding);
    let range = bound.map(|it| it.range);
    let reaches = |range: MemoryRange| range.address == u64::from(LOADED) && range.bytes >= 256;
    assert!(range.is_some_and(reaches), "{memory:?}");
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn a_formatted_load_compiled_for_another_shape_is_refused() {
    let other = [0, 4 << 16, 64, 1 << 28 | 4 << 12 | 0xfac];
    let error = check(STORES, other, |_| {}).expect_err("another shape");
    assert!(error.contains("compiled for another V# shape"), "{error}");
}

#[test]
fn a_store_over_the_loaded_bytes_is_refused() {
    let error = check(LOADED + 0x40, V_SHARP, |_| {}).expect_err("a store over the load");
    assert!(error.contains("loads"), "{error}");
}

#[test]
fn memory_that_isnt_what_the_load_reads_is_refused() {
    let shorter = |bindings: &mut Vec<BoundMemory>| {
        for bound in bindings
            .iter_mut()
            .filter(|it| it.range.address == u64::from(LOADED))
        {
            bound.range.bytes -= 4;
        }
    };
    let error = check(STORES, V_SHARP, shorter).expect_err("too little memory");
    assert!(error.contains("its formatted load reads"), "{error}");
}
