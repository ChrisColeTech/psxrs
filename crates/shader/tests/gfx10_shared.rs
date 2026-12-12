//! The group's shared memory (LDS): where the module puts its barriers (the lockstep rule,
//! `translate/shared.rs`), what is refused, and that every module validates. The device run
//! against the 64-lane interpreter is `gpu gfx10_shared`. `llvm-mc -mcpu=gfx1013` assembled
//! the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::shared_program::{self, GROUP, RESOURCES, S_ENDPGM, STORED};
use shader::{DispatchEntry, DispatchModule, Operation, ShaderBinary, compile_dispatch};

fn barriers(module: &DispatchModule) -> (usize, usize) {
    let block = &module.program().block;
    let count = |group: bool| {
        let found = block.iter().filter(|operation| {
            matches!(operation, Operation::Barrier { group: found, .. } if *found == group)
        });
        found.count()
    };
    (count(true), count(false))
}

fn valid(module: &DispatchModule) {
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("{message}");
    }
}

fn module(binary: &ShaderBinary) -> DispatchModule {
    compile_dispatch(binary).unwrap_or_else(|error| panic!("{error}"))
}

/// The interpreter's answers that show the lanes met: lane 0 read lane 1's word, the update
/// found the added word, and `addtid` gave the lane its own word back.
#[test]
fn the_interpreter_gives_the_consoles_answers() {
    let found = shared_program::expected();
    let at = |register: usize, lane: usize| found[shared_program::place(register, lane)];
    assert_eq!(at(0, 0), 0x1101);
    assert_eq!(at(0, 63), 0x1100);
    assert_eq!(at(1, 5), 0x1105 + 5);
    assert_eq!((at(2, 5), at(3, 5)), (0x110a, 5));
    assert_eq!((at(4, 5), at(5, 5)), (0x110a, 0x110a));
    // Lane 5's third dword was 0x000f1923 (5 * 0x30507): byte 1 then 0x05, bytes 2 and 3 0.
    assert_eq!((at(6, 5), at(7, 5)), (5, 0));
    assert_eq!(at(8, 5), 0x0523_8888);
    assert_eq!(at(9, 5), 0x1105);
    assert_eq!((at(10, 5), at(11, 5)), (0x1105, 24));
    assert_eq!(found.len(), STORED.len() * GROUP as usize);
}

/// Every access that may meet another lane's of an earlier instruction gets a group barrier
/// before it; `s_barrier` is one too. The module validates.
#[test]
fn conflicting_accesses_are_ordered_by_group_barriers() {
    let module = module(&shared_program::binary(RESOURCES));
    let (group, own) = barriers(&module);
    // After the three first stores (2), read after write, update after read, read after
    // update, update after read, a different update, store after update, store, read, read,
    // `addtid` store after read, read, store, s_barrier, read: at least twelve.
    assert!(group >= 12, "{group} group barriers");
    assert_eq!(own, 0);
    valid(&module);
}

/// The program's own `s_barrier` makes buffer and image writes seen too; a barrier the
/// translator adds for shared memory's lockstep names shared memory alone, which the device
/// does less for (docs/waves/DEV4-FL.md).
#[test]
fn an_added_barrier_names_shared_memory_alone() {
    let module = module(&shared_program::binary(RESOURCES));
    let block = &module.program().block;
    let shared_only = |wanted: bool| {
        let found = block.iter().filter(|operation| {
            matches!(operation, Operation::Barrier { group: true, shared_only, .. }
                if *shared_only == wanted)
        });
        found.count()
    };
    assert_eq!(shared_only(false), 1, "the program has one s_barrier");
    assert!(shared_only(true) >= 11);
    // In the module: AcquireRelease with WorkgroupMemory (0x108), and with UniformMemory and
    // ImageMemory as well (0x948) for the program's own.
    let words = module.words_to_validate();
    let semantics = |value: u32| {
        let constant = |it: &&[u32]| it[0] == (4 << 16 | 43) && it[3] == value;
        let ids: Vec<u32> = (words.windows(4).filter(constant).map(|it| it[2])).collect();
        let barrier = |it: &&[u32]| it[0] == (4 << 16 | 224) && ids.contains(&it[3]);
        words.windows(4).filter(barrier).count()
    };
    assert_eq!(semantics(0x948), shared_only(false));
    assert_eq!(semantics(0x108), shared_only(true));
}

/// `ds_*_addtid_b32` from one known base in a group of one wave: every lane has its own
/// dwords, so only the thread's own accesses are ordered.
#[test]
fn lane_private_memory_needs_no_group_barrier() {
    let body = [
        0xbefc_03ff, // s_mov_b32 m0, 0x200
        0x0000_0200,
        0xdac0_0000, // ds_write_addtid_b32 v0
        0x0000_0000,
        0xdac4_0000, // ds_read_addtid_b32 v2
        0x0200_0000,
        0x3402_0082, // v_lshlrev_b32 v1, 2, v0
        0xe070_1000, // buffer_store_dword v2, v1, s[0:3], 0 offen
        0x8000_0201,
    ];
    let mut binary = shared_program::binary(RESOURCES);
    let words = body.iter().chain(&[S_ENDPGM]);
    binary.code = words.flat_map(|word| word.to_le_bytes()).collect();
    let module = module(&binary);
    assert_eq!(barriers(&module), (0, 1));
    valid(&module);

    // A second base 4 bytes on lets lane 1's store meet lane 0's: translated again with
    // group barriers.
    let more = [0xbefc_03ff, 0x0000_0204, 0xdac0_0000, 0x0000_0000];
    let words = body.iter().chain(&more).chain(&[S_ENDPGM]);
    binary.code = words.flat_map(|word| word.to_le_bytes()).collect();
    let again = compile_dispatch(&binary).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(barriers(&again), (2, 0));
    valid(&again);
}

#[test]
fn shared_memory_the_group_does_not_have_is_refused() {
    let error = compile_dispatch(&shared_program::binary(0x88)).expect_err("refused");
    let error = error.to_string();
    assert!(error.contains("LDS_SIZE 0"), "{error}");
}

/// Threads past a size in threads don't run, so they would never reach a barrier.
#[test]
fn a_group_barrier_in_a_dispatch_that_ends_inside_a_group_is_refused() {
    let mut binary = shared_program::binary(RESOURCES);
    let entry = binary.registers.dispatch.expect("an entry");
    binary.registers.dispatch = Some(DispatchEntry {
        ends_inside_group: true,
        ..entry
    });
    let error = compile_dispatch(&binary).expect_err("refused").to_string();
    assert!(error.contains("may end inside a group"), "{error}");
}

/// The entry state's LDS_SIZE is in blocks of 128 dwords, on gfx7 as on gfx10.
#[test]
fn the_group_has_the_dwords_its_entry_state_gives() {
    let entry = DispatchEntry::of(shader::Generation::Gfx10, RESOURCES).expect("an entry");
    assert_eq!(entry.shared_dwords, 640);
    let gfx7 = DispatchEntry::of(shader::Generation::Gfx7, RESOURCES).expect("an entry");
    assert_eq!(gfx7.shared_dwords, 640);
    // Second Son's dispatch at `ce1675e0`: 14 user words, x and y groups, two thread
    // numbers and 14 blocks of LDS.
    let second_son = DispatchEntry::of(shader::Generation::Gfx7, 0x0007_0b9c).expect("an entry");
    assert_eq!(second_son.shared_dwords, 14 * 128);
}
