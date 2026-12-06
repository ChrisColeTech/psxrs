//! Buffer atomics in a dispatch: the order-free 32-bit updates, with and without `glc`, run
//! where the console's range check keeps them, which each dispatch's V# must agree with.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchModule, DispatchSize, Error, Generation,
    MemoryRange, Operation, ShaderBinary, ShaderRegisters, ShaderStage, TexelAtomic,
    compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_lshlrev_b32 v2, 2, v0; buffer_load_dword v3, v2, s[4:7], 0 offen; s_waitcnt vmcnt(0):
/// v3 is a word each thread loads, so no rule over the thread numbers places it. Then
/// v_mov_b32 v1, 1: the word most updates add.
const LOADED: [u32; 5] = [
    0x3404_0082,
    0xe030_1000,
    0x8001_0302,
    0xbf8c_3f70,
    0x7e02_0281,
];
/// buffer_atomic_umin v0, v3, s[0:3], 0 offen
const UMIN_OFFEN: [u32; 2] = [0xe0d8_1000, 0x8000_0003];
/// buffer_atomic_add v1, v3, s[0:3], 0 idxen glc; buffer_store_dword v1, v2, s[8:11], 0 offen
const ADD_SLOT: [u32; 4] = [0xe0c8_6000, 0x8000_0103, 0xe070_1000, 0x8002_0102];
/// buffer_atomic_add v1, v0, s[0:3], 0 idxen offset:4
const ADD_FIELD: [u32; 2] = [0xe0c8_2004, 0x8000_0100];
/// buffer_atomic_add v1, off, s[0:3], 0 offset:16 glc; buffer_store_dword v1, v2, s[8:11], 0
/// offen: a counter every thread takes a number from.
const COUNTER: [u32; 4] = [0xe0c8_4010, 0x8000_0100, 0xe070_1000, 0x8002_0102];
/// buffer_atomic_add v1, v[2:3], s[0:3], 0 idxen offen: a loaded offset in the record.
const ADD_LOADED_FIELD: [u32; 2] = [0xe0c8_3000, 0x8000_0102];
/// Twelve user words and thread x.
const RESOURCES: u32 = 12 << 1;
const USER_WORDS: usize = 12;
const BYTES: u32 = 0x1000;
/// A gfx10 V#'s range check field and the stride field.
const RANGE_SHIFT: u32 = 28;
const STRIDE_SHIFT: u32 = 16;

fn compiled(words: &[u32]) -> Result<DispatchModule, Error> {
    let words = [&LOADED[..], words, &[S_ENDPGM]].concat();
    let mut registers = ShaderRegisters::compute(vec![0; USER_WORDS]);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    registers.workgroup_size = [64, 1, 1];
    compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })
}

/// The atomic buffer's V# (s[0:3]): stride, records and range check; its binding's bytes.
#[derive(Clone, Copy)]
struct Atomic {
    stride: u32,
    records: u32,
    check: u32,
    bound: u32,
}

/// Checks one group of 64 threads, the V#s in s[4:7] and s[8:11] raw ones of `BYTES`, and
/// answers the module's words.
fn checked(module: &DispatchModule, atomic: Atomic) -> Result<Vec<u32>, Error> {
    let mut user_data = vec![0; USER_WORDS];
    let mut bindings = Vec::new();
    for (index, buffer) in module.resources().buffers.iter().enumerate() {
        let first = usize::from(buffer.location.register);
        let address = support::dispatch::address(index);
        let (descriptor, bytes) = match first {
            0 => {
                let high = atomic.stride << STRIDE_SHIFT;
                let words = [
                    address as u32,
                    high,
                    atomic.records,
                    atomic.check << RANGE_SHIFT,
                ];
                (words, atomic.bound)
            }
            _ => ([address as u32, 0, BYTES, 3 << RANGE_SHIFT], BYTES),
        };
        user_data[first..first + 4].copy_from_slice(&descriptor);
        let range = MemoryRange {
            address,
            bytes: bytes.into(),
        };
        let binding = buffer.binding;
        bindings.push(BoundMemory { binding, range });
    }
    let others = support::dispatch::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    let approved = module.check(&dispatch, &mut |_| None)?;
    Ok(approved.run(|inputs| inputs.spirv.to_vec()))
}

const RAW: Atomic = Atomic {
    stride: 0,
    records: BYTES,
    check: 3,
    bound: BYTES,
};
const RECORDS: Atomic = Atomic {
    stride: 16,
    records: 64,
    check: 0,
    bound: 1024,
};

fn passes(module: &DispatchModule, atomic: Atomic) {
    let words = checked(module, atomic).unwrap_or_else(|error| panic!("{error}"));
    assert!(support::spirv_val(&words), "spirv-val");
}

fn refused(module: &DispatchModule, atomic: Atomic, part: &str) {
    let error = checked(module, atomic).expect_err("refused");
    assert!(error.to_string().contains(part), "{error}");
}

#[test]
fn an_update_at_a_loaded_offset_runs_under_the_raw_range_rule() {
    let module = compiled(&UMIN_OFFEN).expect("compiles");
    let updates: Vec<TexelAtomic> = (module.program().block.iter())
        .filter_map(|effect| match effect {
            Operation::StoreDword {
                update: Some(update),
                guard: Some(_),
                ..
            } => Some(update.op),
            _ => None,
        })
        .collect();
    assert_eq!(updates, [TexelAtomic::UnsignedMin]);
    passes(&module, RAW);
    // Checks 1 and 2 keep any offset of a raw buffer: the module's rule would drop some.
    refused(&module, Atomic { check: 1, ..RAW }, "range check 1");
    refused(&module, Atomic { check: 2, ..RAW }, "range check 2");
    // A binding shorter than the V#'s records.
    refused(
        &module,
        Atomic {
            bound: 0x800,
            ..RAW
        },
        "past the 0x800 bytes bound",
    );
}

#[test]
fn a_record_update_runs_under_the_structured_range_rule() {
    let module = compiled(&ADD_FIELD).expect("compiles");
    passes(&module, RECORDS);
    // Check 1 bounds only the index: the same rule when the offset is inside the stride.
    passes(
        &module,
        Atomic {
            check: 1,
            ..RECORDS
        },
    );
    refused(
        &module,
        Atomic { stride: 0, ..RAW },
        "index into a V# with no stride",
    );
    let module = compiled(&ADD_LOADED_FIELD).expect("compiles");
    passes(&module, RECORDS);
    refused(
        &module,
        Atomic {
            check: 1,
            ..RECORDS
        },
        "range check 1",
    );
}

#[test]
fn what_an_update_found_is_each_thread_s_own() {
    // A slot from a counter, and a slot from a loaded record: each thread stores it.
    for words in [&COUNTER[..], &ADD_SLOT] {
        let module = compiled(words).expect("compiles");
        let results = (module.program().block.iter()).filter(|effect| {
            matches!(effect, Operation::StoreDword { update: Some(update), .. } if update.result.is_some())
        });
        assert_eq!(results.count(), 1);
        let atomic = match words.len() {
            4 if words[0] == COUNTER[0] => RAW,
            _ => RECORDS,
        };
        passes(&module, atomic);
    }
}

#[test]
fn an_update_meets_no_load_or_store_of_its_memory() {
    // buffer_load_dword v0, v2, s[0:3], 0 offen, the word the update takes (after it, the
    // translator refuses the load, `memory_order`); then a store before an update.
    let load = [0xe030_1000, 0x8000_0002, UMIN_OFFEN[0], UMIN_OFFEN[1]];
    let module = compiled(&load).expect("compiles");
    refused(&module, RAW, "loads");
    let store = [0xe070_1000, 0x8000_0102, UMIN_OFFEN[0], UMIN_OFFEN[1]];
    let module = compiled(&store).expect("compiles");
    refused(&module, RAW, "the same place");
}

/// An add and a maximum through one binding: only where no dword can be both's.
#[test]
fn updates_of_two_kinds_share_a_binding_only_apart() {
    // buffer_atomic_umax v1, v0, s[0:3], 0 idxen offset:8: field 8 of 16-byte records.
    let umax = [0xe0e0_2008, 0x8000_0100];
    // buffer_atomic_add v1, off, s[0:3], 0 offset:4 (never a field at 8), then offset:8.
    let apart = [[0xe0c8_0004, 0x8000_0100], umax].concat();
    passes(&compiled(&apart).expect("compiles"), RECORDS);
    let on_the_field = [[0xe0c8_0008, 0x8000_0100], umax].concat();
    let module = compiled(&on_the_field).expect("compiles");
    refused(&module, RECORDS, "two atomics of different kinds");
    // An add at byte 16 and a minimum at a loaded offset.
    let anywhere = [[0xe0c8_0010, 0x8000_0100], UMIN_OFFEN].concat();
    let module = compiled(&anywhere).expect("compiles");
    refused(&module, RAW, "two atomics of different kinds");
}

#[test]
fn updates_without_a_rule_are_refused_by_name() {
    for (words, part) in [
        ([0xe0c8_1000, 0x0800_0103], "a scalar offset"),
        ([0xe0c0_1000, 0x8000_0103], "depends on the order"),
        ([0xe0c4_1000, 0x8000_0403], "depends on the order"),
        ([0xe0f0_1000, 0x8000_0103], "depends on the order"),
        ([0xe0fc_1000, 0x8000_0103], "a float minimum"),
        ([0xe148_1000, 0x8000_0403], "a 64-bit atomic"),
    ] {
        let error = compiled(&words).expect_err("refused");
        assert!(error.to_string().contains(part), "{error}");
    }
}
