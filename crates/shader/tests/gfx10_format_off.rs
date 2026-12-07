//! `buffer_store_format_*` and `buffer_load_format_*` with no address register (`off`: neither
//! `idxen` nor `offen`, GTA VI's `f54c712a` stores `buffer_store_format_x v0, off, s[4:7], 0`):
//! the decoder lists no address, so the lowering gives the record of the others' (index 0 for
//! a load; an unread register for a store). Every address mode of the stores compiles for a
//! dispatch, and the loads with `off` and `idxen` do, each with the V# in the user words.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

use shader::{
    BufferShape, DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_mov_b32 v0 to v3, 1.0
const DATA: [u32; 4] = [0x7e00_02f2, 0x7e02_02f2, 0x7e04_02f2, 0x7e06_02f2];
/// The stores, by what they say: x, xy and xyzw with `off`, then `offen`, `idxen` and both.
const STORES: [(&str, [u32; 2]); 8] = [
    ("x off", [0xe010_0000, 0x8001_0000]),
    ("xy off offset:8", [0xe014_0008, 0x8001_0000]),
    ("xyzw off", [0xe01c_0000, 0x8001_0000]),
    ("x offen", [0xe010_1000, 0x8001_0001]),
    ("x idxen", [0xe010_2000, 0x8001_0001]),
    ("x idxen offen", [0xe010_3000, 0x8001_0001]),
    ("x off, again", [0xe010_0000, 0x8001_0000]),
    ("x idxen, again", [0xe010_2000, 0x8001_0001]),
];
/// buffer_load_format_x v1, off, s[4:7], 0; buffer_load_format_xyzw v[4:7], off, s[4:7], 0
/// offset:16; and with idxen: buffer_load_format_x v1, v0, s[4:7], 0 idxen.
const LOADS: [(&str, [u32; 2]); 3] = [
    ("x off", [0xe000_0000, 0x8001_0100]),
    ("xyzw off offset:16", [0xe00c_0010, 0x8001_0404]),
    ("x idxen", [0xe000_2000, 0x8001_0100]),
];
/// The V#: 32_FLOAT, range check 1.
const V_SHARP: [u32; 4] = [0x1000, 4 << 16, 64, 1 << 28 | 22 << 12 | 0xfac];

fn binary(words: &[u32], shapes: Vec<BufferShape>) -> ShaderBinary {
    let mut user = vec![0; 4];
    user.extend(V_SHARP);
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = [64, 1, 1];
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, 0x90).expect("entry"));
    registers.buffer_shapes = shapes;
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

#[test]
fn every_address_mode_of_a_formatted_store_compiles() {
    for (name, store) in STORES {
        let words = [&DATA[..], &store, &[S_ENDPGM]].concat();
        let compiled = compile_dispatch(&binary(&words, Vec::new()));
        compiled.unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}

/// v_mov_b32 v4, v0; v_mov_b32 v0, 1.0.
const THREAD: [u32; 2] = [0x7e08_0300, 0x7e00_02f2];
/// s_and_saveexec_b64 s[20:21], vcc
const ONLY: u32 = 0xbe94_246a;

/// Checks a dispatch of 64 threads, each running `compare` and `guard` before its `off` store.
fn checked(compare: &[u32], guard: bool) -> Result<(), String> {
    let store = STORES[0].1;
    let mut words = [&THREAD[..], compare].concat();
    words.extend(guard.then_some(ONLY));
    words.extend(store);
    words.push(S_ENDPGM);
    let binary = binary(&words, Vec::new());
    let user = binary.registers.user_sgprs.clone();
    let module = compile_dispatch(&binary).expect("compiles");
    let mut nothing = |_: u64| None;
    let bindings = module.buffer_memory(&user, &mut nothing).expect("memory");
    let none = || shader::Work::Known(Vec::new());
    let others = shader::OtherWork {
        same_queue: none(),
        other_queues: none(),
        gpu_copies: none(),
        cpu: none(),
    };
    let memory = shader::DispatchMemory {
        first_group: [0; 3],
        size: shader::DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    let approved = module.check(&memory, &mut nothing);
    approved.map(|_| ()).map_err(|error| error.to_string())
}

/// v_cmp_eq_u32 vcc, 0, v4; v_cmp_eq_u32 vcc, 1, v4; v_cmp_gt_u32 vcc, 2, v4.
const IS_0: [u32; 1] = [0x7d84_0880];
const IS_1: [u32; 1] = [0x7d84_0881];
const BELOW_2: [u32; 1] = [0x7d88_0882];

#[test]
fn a_store_only_one_thread_runs_may_be_at_one_place() {
    checked(&IS_0, true).expect("thread 0 alone stores");
    checked(&IS_1, true).expect("thread 1 alone stores");
}

#[test]
fn a_store_two_threads_or_all_run_at_one_place_is_refused() {
    for (compare, guard) in [(&BELOW_2[..], true), (&IS_0[..], false)] {
        let error = checked(compare, guard).expect_err("refused");
        assert!(
            error.contains("two threads may store to the same"),
            "{error}"
        );
    }
}

#[test]
fn a_formatted_load_with_no_address_register_compiles() {
    let shape = BufferShape::of(V_SHARP).expect("a shape");
    for (name, load) in LOADS {
        let words = [&load[..], &[S_ENDPGM]].concat();
        let compiled = compile_dispatch(&binary(&words, vec![shape]));
        compiled.unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}
