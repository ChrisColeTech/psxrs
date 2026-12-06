//! A buffer each thread loads and stores back at its own record (GTA VI's eboot.bin@a3f6878,
//! dispatch `62f2c13c`: `buffer_load_dwordx4` at an index, some words replaced, and
//! `buffer_store_dwordx4` at the same index). `llvm-mc -mcpu=gfx1013
//! -mattr=+wavefrontsize64` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchSize, Error, Generation, MemoryRange,
    ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

/// v_lshl_add_u32 v8, s8, 6, v0: the thread's place in the dispatch, from the group number;
/// buffer_load_dwordx4 v[0:3], v8, s[0:3], 0 idxen; s_waitcnt vmcnt(0).
const LOAD: [u32; 5] = [
    0xd746_0008,
    0x0401_0c08,
    0xe038_2000,
    0x8000_0008,
    0xbf8c_3f70,
];
/// v_and_b32 v4, 15, v0; v_cmp_eq_u32 vcc, 0, v4; v_cndmask_b32_e64 v0, v0, s4, vcc: the
/// first word replaced by s4 when its low four bits are 0.
const CHANGE: [u32; 4] = [0x3608_008f, 0x7d84_0880, 0xd501_0000, 0x01a8_0900];
/// buffer_store_dwordx4 v[0:3], v8, s[0:3], 0 idxen
const STORE_OWN: [u32; 2] = [0xe078_2000, 0x8000_0008];
/// v_add_nc_u32 v9, 1, v8; buffer_store_dwordx4 v[0:3], v9, s[0:3], 0 idxen: the next
/// thread's record.
const STORE_NEXT: [u32; 3] = [0x4a12_1081, 0xe078_2000, 0x8000_0009];
const END: u32 = 0xbf81_0000;
/// Eight user words, then the group's x number; the thread's x number in v0.
const RESOURCES: u32 = 0x90;
const GROUP: u32 = 64;
const GROUPS: u32 = 4;
const AT: u64 = 0x10_0000;
const STRIDE: u32 = 16;
/// One record more than the threads, so the next thread's record is in range too.
const RECORDS: u32 = GROUP * GROUPS + 1;

fn check(store: &[u32]) -> Result<(), Error> {
    let mut registers = ShaderRegisters::compute(vec![0; 8]);
    registers.workgroup_size = [GROUP, 1, 1];
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES)?);
    let words = [&LOAD[..], &CHANGE, store, &[END]].concat();
    let module = compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })?;
    let descriptor = [AT as u32, (AT >> 32) as u32 | STRIDE << 16, RECORDS, 0];
    let user_data = [&descriptor[..], &[0x55, 0, 0, 0]].concat();
    let range = MemoryRange {
        address: AT,
        bytes: u64::from(STRIDE * RECORDS),
    };
    let bindings: Vec<BoundMemory> = (module.resources().buffers.iter())
        .map(|buffer| BoundMemory {
            binding: buffer.binding,
            range,
        })
        .collect();
    let others = support::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([GROUPS, 1, 1]),
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    module.check(&dispatch, &mut |_| None).map(|_| ())
}

/// It was refused before as "binding 0 stores to memory that binding 0 loads".
#[test]
fn a_record_loaded_and_stored_back_by_its_own_thread_is_accepted() {
    check(&STORE_OWN).expect("each thread loads only the record it alone stores");
}

/// Stored at the next index, a thread would write the record the next thread loads.
#[test]
fn a_record_stored_where_another_thread_loads_is_refused() {
    let text = check(&STORE_NEXT).map_or_else(|error| error.to_string(), |()| "accepted".into());
    assert!(
        text.contains("stores to memory that binding 0 loads"),
        "{text}"
    );
}
