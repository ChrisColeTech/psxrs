//! An image a dispatch loads and stores, and image loads after stores. `llvm-mc -mcpu=gfx1013`
//! assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchSize, Error, Generation, Operation, ShaderBinary, ShaderRegisters,
    ShaderStage, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_mov_b32 v4, v0; v5, v1; v6, v2; v3, v0: each thread's place in a group, and data.
const MOVES: [u32; 4] = [0x7e08_0300, 0x7e0a_0301, 0x7e0c_0302, 0x7e06_0300];
/// image_load v[8:11], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
const LOAD_A: [u32; 2] = [0xf000_0f08, 0x0000_0804];
/// image_store v[8:11], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
const STORE_A: [u32; 2] = [0xf020_0f08, 0x0000_0804];
/// image_store v[8:11], [v5, v4], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D: x and y swapped.
const STORE_A_SWAPPED: [u32; 3] = [0xf020_0f0a, 0x0000_0805, 0x0000_0004];
/// image_store v[0:3], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
const STORE_A_FIRST: [u32; 2] = [0xf020_0f08, 0x0000_0004];
/// image_load v[8:11], v[4:5], s[8:15] dmask:0xf dim:SQ_RSRC_IMG_2D
const LOAD_B: [u32; 2] = [0xf000_0f08, 0x0002_0804];
/// Sixteen user words, the group numbers and the thread numbers.
const RESOURCES_16: u32 = 0x13a0;
/// Two 2D T#s (type 9 in word 3, bits 28 to 31).
const USER_DATA: [u32; 16] = [
    0,
    0,
    0,
    0x9 << 28,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0x9 << 28,
    0,
    0,
    0,
    0,
];

fn compiled(words: &[u32]) -> Result<shader::DispatchModule, Error> {
    let words = [&MOVES[..], words, &[S_ENDPGM]].concat();
    let mut registers = ShaderRegisters::compute(USER_DATA.to_vec());
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES_16).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })
}

/// The check of a dispatch of one group, whose threads' numbers are their places: the module's
/// words, or the refusal.
fn checked(words: &[u32]) -> Result<Vec<u32>, Error> {
    let module = compiled(words).expect("compiles");
    let size = DispatchSize::Groups([1, 1, 1]);
    support::dispatch::run(&module, size, &USER_DATA, |inputs| inputs.spirv.to_vec())
}

/// Each thread loads its texel and stores it back: no other thread touches it. It failed
/// before at compiling ("stored to and read: no rule").
#[test]
fn a_texel_loaded_and_stored_at_one_place_passes_its_check() {
    let spirv = checked(&[&LOAD_A[..], &STORE_A].concat()).expect("checked");
    assert!(support::spirv_val(&spirv), "spirv-val is installed");
}

/// When the store is somewhere else, a thread would read a texel another one stores.
#[test]
fn a_texel_stored_elsewhere_than_loaded_is_refused() {
    let error = checked(&[&LOAD_A[..], &STORE_A_SWAPPED].concat()).expect_err("swapped");
    let text = error.to_string();
    assert!(
        text.contains("stores to memory that binding 0 loads"),
        "{text}"
    );
}

/// A load of another image after a store, in one stretch: the check keeps their memory
/// apart, so it may run first. It failed before as "a load after a store has no rule".
#[test]
fn a_load_of_another_image_may_follow_a_store() {
    let words = [&STORE_A_FIRST[..], &LOAD_B, &STORE_A].concat();
    let spirv = checked(&words).expect("checked");
    assert!(support::spirv_val(&spirv), "spirv-val is installed");
}

/// A load of the image just stored to would run before the store, so gfx10 orders it after the
/// store with a barrier of the thread's own accesses (`translate/order.rs`, `order_load`:
/// assumption, ours: a thread reads its own store, program order). Another thread's store to
/// that place is the dispatch's check (`a_texel_stored_elsewhere_than_loaded_is_refused`).
#[test]
fn a_load_of_the_image_just_stored_to_is_ordered_after_the_store() {
    let words = [&STORE_A_FIRST[..], &LOAD_A, &STORE_A].concat();
    let module = compiled(&words).expect("a load after its own store compiles");
    let block = &module.program().block;
    let store = block
        .iter()
        .position(|effect| matches!(effect, Operation::StoreTexel { .. }))
        .expect("the first store");
    let barrier = block
        .iter()
        .position(|effect| matches!(effect, Operation::Barrier { group: false, .. }))
        .expect("a barrier of the thread's own accesses");
    assert!(store < barrier, "{block:?}");
    let spirv = checked(&words).expect("checked");
    assert!(support::spirv_val(&spirv), "spirv-val is installed");
}
