//! A bindless table of T#s in a dispatch (`dispatch_tables.rs`): each wave of 32 picks entry
//! `v_readfirstlane(v0)` of the table in s[4:7] (its `s_buffer_load`s range-checked by the
//! module, `bounded.rs`, which the table rule sees through) and loads a texel through it. The
//! check reads every whole T# of the table as one of the dispatch's tables, hands them to the
//! run, refuses a T# of another type than the module addresses, and a store over them.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchSize, Generation, MemoryRange,
    ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

const PROGRAM: [u32; 14] = [
    0x7e20_0500, // v_readfirstlane_b32 s16, v0
    0x8f10_8510, // s_lshl_b32 s16, s16, 5
    0xf42c_0202, // s_buffer_load_dwordx8 s[8:15], s[4:7], s16
    0x2000_0000,
    0x7e04_0280, // v_mov_b32 v2, 0
    0x7e06_0280, // v_mov_b32 v3, 0
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xf000_0108, // image_load v1, v[2:3], s[8:15] dmask:0x1 dim:2D
    0x0002_0102,
    0x3422_0082, // v_lshlrev_b32 v17, 2, v0
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v1, v17, s[0:3], 0 offen
    0x8000_0111,
    0xbf81_0000, // s_endpgm
];
const RAW: u32 = 3 << 28;
const STORES: u32 = 0x10_0000;
const TABLE: u32 = 0x20_0000;
const TABLE_BYTES: u32 = 0x1000;
/// The table's T#s: 2D (type 9), every fourth one zeros (the null image).
fn t_sharp(entry: u32) -> [u32; 8] {
    match entry % 4 {
        3 => [0; 8],
        _ => [entry + 1, 0, 0, 9 << 28, 0, 0, 0, 0],
    }
}

fn binary() -> ShaderBinary {
    let user = vec![0; 8];
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = [64, 1, 1];
    registers.wave_size = 32;
    let entry = DispatchEntry::of(Generation::Gfx10, 0x90);
    registers.dispatch = Some(entry.unwrap_or_else(|error| panic!("{error}")));
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: PROGRAM.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// Checks the dispatch with the stores at `stores` and T# `odd` in place of entry 5; the
/// table's T#s the run gets, or the refusal.
fn check(stores: u32, odd: [u32; 8]) -> Result<Vec<[u32; 8]>, String> {
    let module = compile_dispatch(&binary()).unwrap_or_else(|e| panic!("{e}"));
    let plan = module.resources();
    let [table] = plan.table_images.as_slice() else {
        panic!("{:?}", plan.table_images);
    };
    let user = [stores, 0, 256, RAW, TABLE, 0, TABLE_BYTES, RAW];
    let range = |address: u32, bytes: u32| MemoryRange {
        address: address.into(),
        bytes: bytes.into(),
    };
    let mut bindings: Vec<BoundMemory> = (plan.buffers.iter())
        .map(|buffer| BoundMemory {
            binding: buffer.binding,
            range: match buffer.location.register {
                0 => range(stores, 256),
                _ => range(TABLE, TABLE_BYTES),
            },
        })
        .collect();
    // The table's images' memory, apart from the rest.
    let images = range(0x40_0000, 0x10_0000);
    bindings.push(BoundMemory {
        binding: table.binding,
        range: images,
    });
    let others = support::dispatch::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    let mut read = |address: u64| {
        let offset = address.checked_sub(TABLE.into())?;
        let entry = (offset / 32) as u32;
        let words = if entry == 5 { odd } else { t_sharp(entry) };
        (offset < u64::from(TABLE_BYTES)).then(|| words[(offset % 32 / 4) as usize])
    };
    let checked = module
        .check(&dispatch, &mut read)
        .map_err(|e| e.to_string())?;
    Ok(checked.run(|inputs| {
        let [(binding, found)] = inputs.table_images.as_slice() else {
            panic!("{:?}", inputs.table_images);
        };
        assert_eq!(*binding, table.binding);
        assert!(inputs.memory.contains(&BoundMemory {
            binding: table.binding,
            range: images
        }));
        found.clone()
    }))
}

#[test]
fn the_check_reads_every_t_sharp_of_the_table() {
    let found = check(STORES, t_sharp(5)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(found.len(), (TABLE_BYTES / 32) as usize);
    assert!((0..found.len()).all(|entry| found[entry] == t_sharp(entry as u32)));
    let module = compile_dispatch(&binary()).unwrap_or_else(|e| panic!("{e}"));
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn a_t_sharp_of_another_type_is_refused() {
    let volume = [1, 0, 0, 10 << 28, 0, 0, 0, 0];
    let error = check(STORES, volume).expect_err("a 3D T# in a 2D table");
    assert!(
        error.contains("entry 5 of a bindless table has type 10"),
        "{error}"
    );
}

#[test]
fn a_store_over_the_table_is_refused() {
    let error = check(TABLE + 0x100, t_sharp(5)).expect_err("a store over the T#s");
    println!("a store over the table: {error}");
}
