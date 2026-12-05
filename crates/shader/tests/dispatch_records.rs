//! Buffers with a stride, accessed with `idxen` (GTA VI's copy programs): each access's index
//! must be below the V#'s record count and its dword inside its record, or the dispatch is
//! refused. `llvm-mc -mcpu=gfx1013 -mattr=+wavefrontsize64` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchSize, Error, Generation, MemoryRange,
    ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

/// v_lshl_add_u32 v0, s8, 6, v0: the thread's place in the dispatch, from the group number.
const PLACE: [u32; 2] = [0xd746_0000, 0x0401_0c08];
/// buffer_load_dword v1, v0, s[4:7], 0 idxen; s_waitcnt vmcnt(0)
const LOAD: [u32; 3] = [0xe030_2000, 0x8001_0100, 0xbf8c_3f70];
const STORE: [u32; 2] = [0xe070_2000, 0x8000_0100];
/// The same with `offset:4`.
const STORE_SECOND: [u32; 2] = [0xe070_2004, 0x8000_0100];
const STORE_X2: [u32; 2] = [0xe074_2000, 0x8000_0100];
const STORE_X3: [u32; 2] = [0xe07c_2000, 0x8000_0100];
/// buffer_store_dword v1, v0, s[0:3], 0 offen
const STORE_OFFEN: [u32; 2] = [0xe070_1000, 0x8000_0100];
/// v_mov_b32 v2, s8; v_mov_b32 v3, s8: the rest of a wider store's data.
const MOVES: [u32; 2] = [0x7e04_0208, 0x7e06_0208];
const END: u32 = 0xbf81_0000;
/// Eight user words, then the group's x number; the thread's x number in v0.
const RESOURCES: u32 = 0x90;
const GROUP: u32 = 64;
const STORED_AT: u64 = 0x10_0000;
const LOADED_AT: u64 = 0x20_0000;

/// A V#: its address, stride, record count and range check.
fn descriptor(address: u64, stride: u32, records: u32, range: u32) -> [u32; 4] {
    [
        address as u32,
        (address >> 32) as u32 | stride << 16,
        records,
        range << 28,
    ]
}

/// Checks `groups` groups of the program made of `words`, with these two V#s.
fn check(words: &[u32], stored: [u32; 4], loaded: [u32; 4], groups: u32) -> Result<(), Error> {
    sized(words, stored, loaded, DispatchSize::Groups([groups, 1, 1]))
}

fn sized(
    words: &[u32],
    stored: [u32; 4],
    loaded: [u32; 4],
    size: DispatchSize,
) -> Result<(), Error> {
    let mut registers = ShaderRegisters::compute(vec![0; 8]);
    registers.workgroup_size = [GROUP, 1, 1];
    registers.dispatch = Some(DispatchEntry {
        ends_inside_group: matches!(size, DispatchSize::Threads(_)),
        ..DispatchEntry::of(Generation::Gfx10, RESOURCES)?
    });
    let code = words
        .iter()
        .chain(&[END])
        .flat_map(|word| word.to_le_bytes());
    let module = compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: code.collect(),
        registers,
    })?;
    let user_data = [stored, loaded].concat();
    // Each binding is the memory its V# can reach.
    let range = |descriptor: [u32; 4]| {
        let stride = u64::from(descriptor[1] >> 16 & 0x3fff).max(1);
        let address = u64::from(descriptor[1] & 0xffff) << 32 | u64::from(descriptor[0]);
        let bytes = stride * u64::from(descriptor[2]);
        MemoryRange { address, bytes }
    };
    let mut bindings = Vec::new();
    for buffer in &module.resources().buffers {
        let first = usize::from(buffer.location.register);
        let range = range(if first == 0 { stored } else { loaded });
        bindings.push(BoundMemory {
            binding: buffer.binding,
            range,
        });
    }
    let others = support::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size,
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    module.check(&dispatch, &mut |_| None).map(|_| ())
}

fn refused(result: Result<(), Error>, expected: &str) {
    let text = result.map_or_else(|error| error.to_string(), |()| "accepted".into());
    assert!(text.contains(expected), "{expected}: {text}");
}

fn copy(store: [u32; 2]) -> Vec<u32> {
    [&PLACE[..], &LOAD, &MOVES, &store].concat()
}

#[test]
fn a_copy_through_records_is_accepted_when_every_index_is_below_the_count() {
    let loaded = descriptor(LOADED_AT, 4, 256, 0);
    for (store, stride) in [(STORE, 4), (STORE_SECOND, 8), (STORE_X2, 8), (STORE_X3, 12)] {
        let stored = descriptor(STORED_AT, stride, 256, 0);
        check(&copy(store), stored, loaded, 4).expect("in range");
        // Range check 1 limits only the index; every dword here is inside its record too.
        let stored = descriptor(STORED_AT, stride, 256, 1);
        check(&copy(store), stored, loaded, 4).expect("in range");
    }
}

#[test]
fn an_index_that_may_reach_the_record_count_is_refused() {
    let (stored, loaded) = (
        descriptor(STORED_AT, 4, 256, 0),
        descriptor(LOADED_AT, 4, 255, 0),
    );
    refused(check(&copy(STORE), stored, loaded, 4), "record 255 of 255");
    let loaded = descriptor(LOADED_AT, 4, 256, 0);
    refused(check(&copy(STORE), stored, loaded, 5), "record 319 of 256");
}

/// A size in threads that ends inside a group: the threads past it don't run, so only the
/// threads that run need records (the group is rounded up to 1,024 threads here).
#[test]
fn a_size_in_threads_needs_records_only_for_the_threads_that_run() {
    let loaded = descriptor(LOADED_AT, 4, 1000, 0);
    let stored = descriptor(STORED_AT, 4, 1000, 0);
    let threads = |count| DispatchSize::Threads([count, 1, 1]);
    sized(&copy(STORE), stored, loaded, threads(1000)).expect("1,000 threads, 1,000 records");
    refused(
        sized(&copy(STORE), stored, loaded, threads(1001)),
        "record 1000 of 1000",
    );
}

#[test]
fn a_dword_past_its_record_is_refused() {
    let loaded = descriptor(LOADED_AT, 4, 256, 0);
    // More records than threads, so the dword stays inside the buffer: only the record rule
    // can refuse it, as range check 0 drops it.
    for (store, stride) in [(STORE_SECOND, 4), (STORE_X2, 4), (STORE_X3, 8)] {
        let stored = descriptor(STORED_AT, stride, 1024, 0);
        refused(check(&copy(store), stored, loaded, 4), "of 1024, byte");
    }
}

#[test]
fn a_stride_needs_an_index_and_an_index_needs_a_stride() {
    let loaded = descriptor(LOADED_AT, 4, 256, 0);
    let stored = descriptor(STORED_AT, 4, 256, 0);
    let offen = copy(STORE_OFFEN);
    refused(
        check(&offen, stored, loaded, 4),
        "a V# with a stride of 4, no index",
    );
    let raw = descriptor(STORED_AT, 0, 0x1000, 3);
    refused(
        check(&copy(STORE), raw, loaded, 4),
        "an index into a V# with no stride",
    );
}

#[test]
fn range_checks_2_and_3_with_a_stride_are_refused() {
    let loaded = descriptor(LOADED_AT, 4, 256, 0);
    for range in [2, 3] {
        let stored = descriptor(STORED_AT, 4, 256, range);
        refused(
            check(&copy(STORE), stored, loaded, 4),
            "with a stride of 4 has no rule",
        );
    }
}

#[test]
fn stores_into_what_the_dispatch_loads_are_refused() {
    let loaded = descriptor(STORED_AT, 4, 256, 0);
    let stored = descriptor(STORED_AT, 4, 256, 0);
    let both = [&PLACE[..], &LOAD, &STORE].concat();
    // Both V#s give the same memory: the check compares bindings by address.
    let found = check(&both, stored, loaded, 4);
    refused(found, "stores to memory that binding");
}
