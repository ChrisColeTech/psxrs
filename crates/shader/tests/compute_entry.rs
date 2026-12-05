//! What a compute program starts with, on both consoles, and what is refused of it.
//! `llvm-mc` assembled the words (`-mcpu=gfx1013`).
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, Error, Generation, Input, ShaderBinary, ShaderRegisters, ShaderStage, ValueKind,
    compile, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_lshlrev_b32 v1, 2, v0; buffer_store_dword v0, v1, s[0:3], 0 offen
const STORE_V0: [u32; 3] = [0x3402_0082, 0xe070_1000, 0x8000_0001];

fn binary(words: &[u32], user_data: usize) -> ShaderBinary {
    let words = words.iter().chain(&[S_ENDPGM]);
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::compute(vec![0; user_data]),
    }
}

fn entry(resources: u32) -> DispatchEntry {
    DispatchEntry::of(Generation::Gfx10, resources).expect("an entry state")
}

/// The inputs a program has when it copies a scalar register to v0 and stores it.
fn inputs(register: u32, dispatch: DispatchEntry) -> Result<Vec<Input>, Error> {
    // v_mov_b32 v0, s<register>
    let mut binary = binary(&[&[0x7e00_0200 | register][..], &STORE_V0].concat(), 4);
    binary.registers.dispatch = Some(dispatch);
    // Every thread here stores to the same dword, so only one may run.
    binary.registers.workgroup_size = [1; 3];
    let module = compile_dispatch(&binary)?;
    valid(&support::dispatch::spirv(
        &module,
        &binary.registers.user_sgprs,
    ));
    let values = module.program().values.iter();
    Ok(values
        .filter_map(|value| match value.kind {
            ValueKind::Input(input) => Some(input),
            _ => None,
        })
        .collect())
}

fn valid(spirv: &[u32]) {
    if let Some(Err(message)) = support::validate(spirv) {
        panic!("{message}");
    }
}

#[test]
fn the_enabled_group_numbers_follow_the_user_data_without_gaps() {
    // Four user words, then x, y and z, or only x and z.
    let all = entry(0x1388);
    assert_eq!((all.group_ids, all.thread_ids), ([true; 3], 3));
    for axis in 0..3 {
        let found = inputs(4 + axis, all).expect("compiles");
        assert_eq!(found, [Input::GroupId(axis as u8)]);
    }
    let two = entry(0x288);
    assert_eq!((two.group_ids, two.thread_ids), ([true, false, true], 1));
    assert_eq!(inputs(4, two), Ok(vec![Input::GroupId(0)]));
    assert_eq!(inputs(5, two), Ok(vec![Input::GroupId(2)]));
    let error = inputs(6, two).expect_err("only two group numbers are loaded");
    assert!(error.to_string().contains("nothing has written"), "{error}");
}

#[test]
fn only_the_enabled_thread_numbers_are_loaded() {
    // v_mov_b32 v0, v1
    let words = [&[0x7e00_0301][..], &STORE_V0].concat();
    for (resources, loaded) in [(0x88, false), (0x888, true), (0x1088, true)] {
        let mut binary = binary(&words, 4);
        binary.registers.dispatch = Some(entry(resources));
        assert_eq!(compile_dispatch(&binary).is_ok(), loaded, "0x{resources:x}");
    }
}

#[test]
fn other_bits_of_the_resource_register_are_refused() {
    // Scratch, a trap handler, the group size word, an exception, then a reserved thread
    // number count. LDS has a rule on gfx10 only (`gfx10_shared` checks gfx7's refusal).
    for bit in [0, 6, 10, 13, 24] {
        let error = DispatchEntry::of(Generation::Gfx10, 0x88 | 1 << bit);
        let error = error.expect_err("no rule").to_string();
        assert!(error.contains("field COMPUTE_PGM_RSRC2"), "{error}");
    }
    let error = DispatchEntry::of(Generation::Gfx7, 0x1888).expect_err("reserved");
    assert!(error.to_string().contains("count 3 is reserved"), "{error}");
}

#[test]
fn a_group_every_device_takes_compiles_and_a_larger_one_is_refused_with_its_numbers() {
    let size = |size| {
        let mut binary = binary(&[], 4);
        binary.registers.workgroup_size = size;
        compile(&binary).map(|compiled| compiled.spirv)
    };
    #[rustfmt::skip] // gfx10's own limit is 1,024 threads; the device's are a dispatch's.
    let groups = [[1, 1, 1], [32, 1, 1], [8, 8, 1], [4, 4, 4],
        [128, 1, 1], [16, 16, 1], [1024, 1, 1], [32, 32, 1]];
    for group in groups {
        let spirv = size(group).expect("compiles");
        valid(&spirv);
        // OpExecutionMode <main> LocalSize: six words, opcode 16, mode 17.
        let local = |words: &[u32]| words[0] == 6 << 16 | 16 && words[2] == 17;
        let mode = spirv.windows(6).find(|words| local(words));
        assert_eq!(mode.expect("a local size")[3..], group);
    }
    for (group, reason) in [
        ([0, 1, 1], "0 threads on an axis that takes 1 to 1024"),
        ([1, 1025, 1], "1025 threads on an axis that takes 1 to 1024"),
        ([64, 32, 1], "2048 threads, 1024 over the 1024"),
    ] {
        let error = size(group).expect_err("too large").to_string();
        assert!(error.contains("field COMPUTE_NUM_THREAD"), "{error}");
        assert!(error.contains(reason), "{error}");
    }
}

/// The three words come after every other word, and only a dispatch that may end inside a
/// group has them. Such a module compares the thread's number before it does anything else.
#[test]
fn a_dispatch_that_ends_inside_a_group_has_its_size_in_the_word_block() {
    // v_add_nc_u32 v0, s4, v0: user word 4 is a draw word.
    let mut binary = binary(&[&[0x4a00_0004][..], &STORE_V0].concat(), 5);
    binary.registers.dispatch = Some(entry(0x8a));
    let words = [0; 5];
    let whole = compile_dispatch(&binary).expect("compiles");
    assert_eq!(whole.resources().thread_limits, None);
    let whole = support::dispatch::spirv(&whole, &words);
    binary.registers.dispatch = Some(DispatchEntry {
        ends_inside_group: true,
        ..entry(0x8a)
    });
    let partial = compile_dispatch(&binary).expect("compiles");
    let count = u32::try_from(partial.resources().words.len()).expect("a few words");
    assert_eq!(count, 1);
    assert_eq!(partial.resources().thread_limits, Some(count));
    let partial = support::dispatch::spirv(&partial, &words);
    valid(&partial);
    // OpDecorate <id> BuiltIn GlobalInvocationId: four words, opcode 71, 11 and 28.
    let has_number = |spirv: &[u32]| {
        let mut decorations = spirv.windows(4);
        decorations.any(|words| words[0] == 4 << 16 | 71 && words[2..] == [11, 28])
    };
    assert!(has_number(&partial));
    assert!(!has_number(&whole));
}

#[test]
fn the_first_lane_of_a_value_that_differs_between_lanes_is_refused() {
    // v_readfirstlane_b32 s4, v0; v_mov_b32 v0, s4. First v0 is the thread's number. Then
    // only some lanes have set it: v_mov_b32 v1, s0; v_cmpx_gt_u32 0x20, v0 (a literal);
    // v_mov_b32 v0, s0; s_mov_b64 exec, -1.
    let read = [0x7e08_0500, 0x7e00_0204];
    let masked = [0x7da8_00ff, 0x20, 0x7e00_0200, 0xbefe_04c1];
    for start in [&[][..], &masked] {
        let error = compile_dispatch(&binary(&[start, &read, &STORE_V0].concat(), 4));
        let error = error.expect_err("differs").to_string();
        assert!(error.contains("may differ between lanes"), "{error}");
    }
    // In all of them it's the same: v_mov_b32 v0, s0.
    let same = [&[0x7e00_0200][..], &read, &STORE_V0].concat();
    assert!(compile_dispatch(&binary(&same, 4)).is_ok());
}

/// A wave loads a word once. Each thread here loads it itself, and another thread's store can
/// come between two of those loads.
#[test]
fn the_first_lane_of_a_loaded_value_is_refused() {
    let cases: [(&str, &[u32]); 5] = [
        // s_buffer_load_dword s4, s[0:3], 0
        ("the store's own V#", &[0xf420_0100, 0xfa00_0000]),
        // s_buffer_load_dword s4, s[4:7], 0
        (
            "another V#, perhaps the same memory",
            &[0xf420_0102, 0xfa00_0000],
        ),
        // s_load_dwordx4 s[8:11], s[4:5], 0; s_buffer_load_dword s4, s[8:11], 0
        (
            "a V# from a table",
            &[0xf408_0202, 0xfa00_0000, 0xf420_0104, 0xfa00_0000],
        ),
        // s_load_dword s4, s[4:5], s6
        (
            "a table word at an offset in a register",
            &[0xf400_0102, 0x0c00_0000],
        ),
        // s_buffer_load_dword s4, s[4:7], 0; s_mul_i32 s4, s4, 5
        (
            "a loaded value after arithmetic",
            &[0xf420_0102, 0xfa00_0000, 0x9304_8504],
        ),
    ];
    // v_mov_b32 v1, s4; v_readfirstlane_b32 s5, v1; v_mov_b32 v0, s5.
    let read = [0x7e02_0204, 0x7e0a_0501, 0x7e00_0205];
    let taken = |load: &[u32]| compile_dispatch(&binary(&[load, &read, &STORE_V0].concat(), 8));
    let accepted = cases.iter().filter(|case| match taken(case.1) {
        Ok(_) => true,
        Err(error) => !error.to_string().contains("may differ between lanes"),
    });
    let accepted: Vec<&str> = accepted.map(|case| case.0).collect();
    assert!(accepted.is_empty(), "not refused by name: {accepted:?}");
}

/// The dispatch reads a table word before it starts, so every thread has the same one. The
/// module loads it from the dispatch's words and has no binding for the table.
#[test]
fn the_first_lane_of_a_table_word_is_that_word() {
    // s_load_dword s4, s[4:5], 0; then as above.
    let load = [0xf400_0102, 0xfa00_0000];
    let read = [0x7e02_0204, 0x7e0a_0501, 0x7e00_0205];
    let module = compile_dispatch(&binary(&[&load[..], &read, &STORE_V0].concat(), 8));
    let module = module.expect("compiles");
    let kinds = || module.program().values.iter().map(|value| &value.kind);
    assert!(kinds().any(|kind| matches!(kind, ValueKind::TableWord(_))));
    assert!(!kinds().any(|kind| matches!(kind, ValueKind::BufferWord { .. })));
    // The only buffer is the one it stores to.
    assert_eq!(module.resources().buffers.len(), 1);
    let words = &module.resources().words;
    assert!(words.iter().any(|word| !word.location.hops.is_empty()));
}

/// The first lane that is on can be one that was off before, and never ran the block that the
/// followed lane did.
#[test]
fn the_first_lane_can_be_one_that_skipped_the_block() {
    // v_cmpx_gt_u32 0x20, v0; s_cbranch_execz over the rest but the store; v_mov_b32 v0, s0;
    // s_mov_b64 exec, -1; v_readfirstlane_b32 s4, v0; v_mov_b32 v0, s4.
    let block = [0x7e00_0200, 0xbefe_04c1, 0x7e08_0500, 0x7e00_0204];
    let start = [0x7da8_00ff, 0x20, 0xbf88_0004];
    let error = compile_dispatch(&binary(&[&start[..], &block, &STORE_V0].concat(), 4));
    let error = error.expect_err("a lane that was off").to_string();
    assert!(error.contains("may differ between lanes"), "{error}");
    // Here only the lanes that ran the block are on. s4 is the group's number before it:
    // s_mov_b32 s4, s0; v_mov_b32 v1, s4; v_readfirstlane_b32 s5, v1; v_mov_b32 v0, s5.
    let block = [0xbe84_0300, 0x7e02_0204, 0x7e0a_0501, 0x7e00_0205];
    let mut accepted = binary(&[&start[..], &block, &STORE_V0].concat(), 4);
    accepted.registers.dispatch = Some(entry(0x88));
    if let Err(error) = compile_dispatch(&accepted) {
        panic!("{error}");
    }
}
