//! Stores at a slot a counter gave (`buffer_atomic_add ... glc`, then a store at the number
//! plus a word): guarded by the console's range rule, and accepted only where no two threads
//! can get one slot. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchModule, DispatchSize, Error, Generation,
    MemoryRange, Operation, ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
const WAIT: u32 = 0xbf8c_3f70;
/// v_mov_b32 v1, 1
const ONE: u32 = 0x7e02_0281;
/// buffer_atomic_add v1, off, s[0:3], 0 offset:16 glc
const COUNT: [u32; 2] = [0xe0c8_4010, 0x8000_0100];
/// v_add_nc_u32 v2, s8, v1: the slot, the number plus a word every thread has alike.
const PLUS_WORD: u32 = 0x4a04_0208;
/// buffer_store_dwordx2 v[0:1], v2, s[4:7], 0 idxen; buffer_store_dword v0, v2, s[4:7], 0
/// idxen offset:8: a thread's record of 12 bytes.
const RECORD: [u32; 4] = [0xe074_2000, 0x8001_0002, 0xe070_2008, 0x8001_0002];
/// v_cmpx_ne_u32 0, v0: thread 0 takes no number.
const NOT_FIRST: u32 = 0x7daa_0080;
const USER_WORDS: usize = 12;
const RESOURCES: u32 = 12 << 1;
const RANGE_SHIFT: u32 = 28;
const STRIDE_SHIFT: u32 = 16;

fn compiled(words: &[u32]) -> Result<DispatchModule, Error> {
    let words = [words, &[S_ENDPGM]].concat();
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

/// A V#: stride, records, range check.
type Shape = (u32, u32, u32);
/// The counter's V# (s[0:3]) and the records' (s[4:7]).
const COUNTER: Shape = (0, 0x100, 3);
const RECORDS: Shape = (16, 64, 0);

fn checked(module: &DispatchModule, (counter, records): (Shape, Shape)) -> Result<(), Error> {
    let mut user_data = vec![0; USER_WORDS];
    user_data[8] = 5;
    let mut bindings = Vec::new();
    for (index, buffer) in module.resources().buffers.iter().enumerate() {
        let first = usize::from(buffer.location.register);
        let address = support::dispatch::address(index);
        let (stride, count, check) = if first == 0 { counter } else { records };
        let words = [
            address as u32,
            stride << STRIDE_SHIFT,
            count,
            check << RANGE_SHIFT,
        ];
        user_data[first..first + 4].copy_from_slice(&words);
        let bytes = match stride {
            0 => count,
            _ => stride * count,
        };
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
    let words = approved.run(|inputs| inputs.spirv.to_vec());
    assert!(support::spirv_val(&words), "spirv-val");
    Ok(())
}

fn refused(words: &[u32], shapes: (Shape, Shape), part: &str) {
    let module = compiled(words).expect("compiles");
    let error = checked(&module, shapes).expect_err("refused");
    assert!(error.to_string().contains(part), "{error}");
}

#[test]
fn a_store_at_a_counter_s_slot_runs_under_the_range_rule() {
    let words = [&[ONE], &COUNT[..], &[WAIT, PLUS_WORD], &RECORD].concat();
    let module = compiled(&words).expect("compiles");
    assert_eq!(module.program().slots.len(), 3);
    let guarded = (module.program().block.iter()).filter(|effect| {
        matches!(
            effect,
            Operation::StoreDword {
                update: None,
                guard: Some(_),
                ..
            }
        )
    });
    assert_eq!(guarded.count(), 3);
    checked(&module, (COUNTER, RECORDS)).unwrap_or_else(|error| panic!("{error}"));
    // Check 1 bounds only the index: the same rule while the record is inside the stride.
    let index_only = (RECORDS.0, RECORDS.1, 1);
    checked(&module, (COUNTER, index_only)).unwrap_or_else(|error| panic!("{error}"));
    refused(&words, (COUNTER, (8, 64, 1)), "range check 1");
    refused(
        &words,
        (COUNTER, (0, 0x100, 3)),
        "index into a V# with no stride",
    );
    // The counter past its V#'s records: every lane would find 0.
    refused(&words, ((0, 16, 3), RECORDS), "out of its V#'s range");
    // Under a lane mask the number is written where the lane is on, as the store runs.
    let masked = [&[NOT_FIRST, ONE], &COUNT[..], &[WAIT, PLUS_WORD], &RECORD].concat();
    let module = compiled(&masked).expect("compiles");
    checked(&module, (COUNTER, RECORDS)).unwrap_or_else(|error| panic!("{error}"));
}

#[test]
fn slots_with_no_rule_are_refused_and_two_counters_meet() {
    let tail = [WAIT, PLUS_WORD, RECORD[0], RECORD[1]];
    // The word added differs between threads: v_add_nc_u32 v2, v0, v1.
    let per_thread = [&[ONE], &COUNT[..], &[WAIT, 0x4a04_0300], &RECORD[..2]].concat();
    refused(&per_thread, (COUNTER, RECORDS), "differ between threads");
    // A counter at each thread's own dword: v_lshlrev_b32 v3, 2, v0; buffer_atomic_add v1,
    // v3, s[0:3], 0 offen glc.
    let own = [&[ONE, 0x3406_0082, 0xe0c8_5000, 0x8000_0103], &tail[..]].concat();
    refused(&own, (COUNTER, RECORDS), "different dword for each thread");
    // An add of each thread's number (v_mov_b32 v1, v0): it may add 0.
    let any = [&[0x7e02_0300], &COUNT[..], &tail].concat();
    refused(&any, (COUNTER, RECORDS), "constant of 1 or more");
    // A minimum at the counter: buffer_atomic_umin v1, off, s[0:3], 0 offset:16.
    let umin = [&[ONE], &COUNT[..], &[0xe0d8_0010, 0x8000_0100], &tail].concat();
    refused(&umin, (COUNTER, RECORDS), "another kind");
    // A second counter at byte 20 (buffer_atomic_add v1, off, s[0:3], 0 offset:20 glc), its
    // slots in the same records (buffer_store_dword v0, v1, s[4:7], 0 idxen).
    let second = [
        ONE,
        0xe0c8_4014,
        0x8000_0100,
        WAIT,
        0xe070_2000,
        0x8001_0001,
    ];
    let two = [&[ONE], &COUNT[..], &tail, &second].concat();
    // Their slots may meet: the console leaves the order open (D1 step 2), and the records
    // aren't loaded, so the dispatch is approved (and reports it, `dispatch_check`).
    let module = compiled(&two).expect("compiles");
    checked(&module, (COUNTER, RECORDS)).unwrap_or_else(|error| panic!("{error}"));
}
