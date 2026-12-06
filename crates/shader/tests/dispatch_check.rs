//! The check a dispatch needs to have its module's words. One dispatch passes, and each test
//! changes one thing about it. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod support;

use std::collections::HashMap;

use shader::{
    BoundMemory, DispatchMemory, DispatchModule, DispatchSize, Generation, MemoryRange,
    OtherAccess, OtherWork, ShaderBinary, ShaderRegisters, ShaderStage, Work, compile_dispatch,
};

/// Each thread stores a loaded word at four times its number, plus an offset. The V# it
/// loads through is in a table, and the offset comes after it.
const COPY: [u32; 11] = [
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0xf408_0202, // s_load_dwordx4 s[8:11], s[4:5], 0
    0xfa00_0000,
    0xf400_0302, // s_load_dword s12, s[4:5], 0x10
    0xfa00_0010,
    0xf420_0104, // s_buffer_load_dword s4, s[8:11], 0
    0xfa00_0000,
    0x7e00_0204, // v_mov_b32 v0, s4
    0xe070_1000, // buffer_store_dword v0, v1, s[0:3], s12 offen
    0x0c00_0001,
    0xbf81_0000, // s_endpgm
];
const TABLE: u32 = 0x5000;
const LOADED: u32 = 0x2_0000;
const STORED: u32 = 0x3_0000;
const RAW: u32 = 3 << 28;

/// One dispatch, as its caller knows it.
struct Facts {
    first_group: [u32; 3],
    size: DispatchSize,
    /// The V# the program stores through, then the table's address.
    user: [u32; 6],
    /// The V# it loads through, then the store's offset.
    table: [u32; 5],
    bindings: Vec<(u32, u64)>,
    others: OtherWork,
}

fn range(address: u32, bytes: u64) -> MemoryRange {
    MemoryRange {
        address: address.into(),
        bytes,
    }
}

fn facts() -> Facts {
    Facts {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user: [STORED, 0, 256, RAW, TABLE, 0],
        table: [LOADED, 0, 16, RAW, 0],
        bindings: vec![(LOADED, 16), (STORED, 256)],
        others: support::nothing_else(),
    }
}

fn module() -> DispatchModule {
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: COPY.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::compute(vec![0; 6]),
    };
    compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"))
}

/// The module's binding for the buffer it stores to, and the one it loads from.
fn bindings(module: &DispatchModule) -> [u32; 2] {
    [true, false].map(|stores| {
        let mut accesses = module.accesses().iter();
        let access = accesses.find(|access| access.stores == stores);
        access.expect("an access").binding
    })
}

fn check(facts: &Facts) -> Result<(), String> {
    let module = module();
    let [stored, loaded] = bindings(&module);
    // `facts.bindings` is in the order loaded, stored, then any extra.
    let bound = [loaded, stored, stored].into_iter().zip(&facts.bindings);
    let bound: Vec<BoundMemory> = bound
        .map(|(binding, (address, bytes))| BoundMemory {
            binding,
            range: range(*address, *bytes),
        })
        .collect();
    let dispatch = DispatchMemory {
        first_group: facts.first_group,
        size: facts.size,
        user_data: &facts.user,
        bindings: &bound,
        others: &facts.others,
    };
    let mut reads = HashMap::new();
    let mut read = |address: u64| {
        *reads.entry(address).or_insert(0) += 1;
        let index = address.checked_sub(TABLE.into())? / 4;
        facts.table.get(index as usize).copied()
    };
    let approved = module.check(&dispatch, &mut read);
    let approved = approved.map_err(|error| error.to_string())?;
    approved.run(|inputs| {
        assert_eq!(inputs.groups, [1; 3]);
        assert_eq!(inputs.user_data, facts.user);
        let descriptor = [0, 1, 2, 3].map(|index| facts.table[index]);
        assert!(inputs.buffers.contains(&(loaded, descriptor)));
        assert_eq!(inputs.memory.len(), 2);
        assert!(inputs.memory.iter().all(|found| bound.contains(found)));
        assert_eq!(inputs.words, [1, 2, 4].map(|index| facts.table[index]));
    });
    // The offset and the V#'s stride and records (`bounded.rs`) are words; each is read once.
    assert_eq!(reads.len(), 5);
    assert!(reads.values().all(|count| *count == 1), "{reads:?}");
    Ok(())
}

type Change = Box<dyn Fn(&mut Facts)>;

/// Each change must be refused with its own reason.
fn refused(cases: Vec<(&str, Change)>) {
    assert_eq!(check(&facts()), Ok(()), "unchanged");
    let wrong = cases.iter().filter_map(|(reason, change)| {
        let mut facts = facts();
        change(&mut facts);
        match check(&facts) {
            Err(error) if error.contains(reason) => None,
            found => Some(format!("{reason}: {found:?}")),
        }
    });
    let wrong: Vec<String> = wrong.collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn memory_that_a_store_shares_is_refused() {
    let alias = |user: u32, loaded: u32| {
        move |facts: &mut Facts| {
            (facts.user[0], facts.table[0]) = (user, loaded);
            (facts.bindings[0].0, facts.bindings[1].0) = (loaded, user);
        }
    };
    refused(vec![
        ("loads", Box::new(alias(STORED, STORED))),
        // Two different V#s: the load's one dword is inside the store's bytes.
        ("loads", Box::new(alias(STORED, STORED + 252))),
        // It stores over the V# it loads through.
        ("the dispatch's tables", Box::new(alias(TABLE, LOADED))),
        (
            "the dispatch's tables",
            Box::new(alias(TABLE - 252, LOADED)),
        ),
    ]);
}

#[test]
fn other_work_must_be_known_and_separate() {
    let other = |address: u32, writes: bool| {
        move |facts: &mut Facts| {
            let range = range(address, 4);
            facts.others.same_queue = Work::Known(vec![OtherAccess { range, writes }]);
        }
    };
    refused(vec![
        (
            "the same queue",
            Box::new(|f| f.others.same_queue = Work::Unknown),
        ),
        (
            "other queues",
            Box::new(|f| f.others.other_queues = Work::Unknown),
        ),
        (
            "GPU copies",
            Box::new(|f| f.others.gpu_copies = Work::Unknown),
        ),
        ("the CPU", Box::new(|f| f.others.cpu = Work::Unknown)),
        (
            "stores to memory that other work",
            Box::new(other(STORED + 252, false)),
        ),
        (
            "stores to memory that other work",
            Box::new(other(STORED, true)),
        ),
        (
            "loads memory that other work",
            Box::new(other(LOADED, true)),
        ),
        (
            "writes the dispatch's tables",
            Box::new(other(TABLE + 12, true)),
        ),
    ]);
    // Other work may read what the dispatch only reads, its tables included.
    for address in [LOADED, TABLE, STORED + 256] {
        let mut facts = facts();
        other(address, false)(&mut facts);
        assert_eq!(check(&facts), Ok(()), "0x{address:x}");
    }
}

#[test]
fn a_binding_must_be_its_v_sharp_and_hold_every_access() {
    refused(vec![
        ("starts at", Box::new(|f| f.bindings[1].0 += 4)),
        ("has no memory", Box::new(|f| f.bindings.truncate(1))),
        ("given twice", Box::new(|f| f.bindings.push((STORED, 256)))),
        ("out of range", Box::new(|f| f.bindings[1].1 = 255)),
        ("out of range", Box::new(|f| f.user[2] = 255)),
        ("out of range", Box::new(|f| f.table[2] = 3)),
        ("out of range", Box::new(|f| f.table[4] = 4)),
        ("out of range", Box::new(|f| f.table[4] = u32::MAX - 3)),
        ("a stride of 4", Box::new(|f| f.user[1] = 4 << 16)),
        ("swizzled", Box::new(|f| f.user[1] = 1 << 31)),
        ("adds the lane", Box::new(|f| f.user[3] |= 1 << 23)),
        ("isn't a buffer's", Box::new(|f| f.user[3] |= 1 << 30)),
        ("range check 0", Box::new(|f| f.user[3] = 0)),
        (
            "isn't a whole dword",
            Box::new(|f| (f.user[0], f.bindings[1].0) = (STORED + 2, STORED + 2)),
        ),
        ("unmapped", Box::new(|f| f.user[4] = TABLE + 4)),
    ]);
}

#[test]
fn the_dispatch_must_match_the_module_and_its_threads_stores_must_be_apart() {
    let groups = |first, groups| {
        move |facts: &mut Facts| {
            facts.first_group = [first, 0, 0];
            facts.size = DispatchSize::Groups(groups);
        }
    };
    let threads = |facts: &mut Facts| facts.size = DispatchSize::Threads([64, 1, 1]);
    refused(vec![
        ("two threads may store", Box::new(groups(0, [2, 1, 1]))),
        ("two threads may store", Box::new(groups(0, [1, 1, 2]))),
        ("thread limits are None", Box::new(threads)),
        ("groups from", Box::new(groups(0, [1, 0, 1]))),
        ("groups from", Box::new(groups(u32::MAX, [2, 1, 1]))),
    ]);
}
