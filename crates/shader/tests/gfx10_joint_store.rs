//! A texel store whose coordinate is a thread's place shifted right (`x >> 1`): the threads of
//! a block store to one texel, in an order the console leaves open (`dispatch_texels.rs`, a
//! joint store). GTA VI's `60711e70` stores the means of its mip levels so. The check takes
//! one store's own threads sharing a texel, and nothing that reads or interleaves with it.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_lshl_add_u32 v4, s8, 3, v0; v_lshl_add_u32 v5, s9, 3, v1; v_mov_b32 v6, s10; v3, v0:
/// each thread's place in the dispatch, for groups of 8 x 8 x 1.
const PLACES: [u32; 6] = [
    0xd746_0004,
    0x0401_0608,
    0xd746_0005,
    0x0405_0609,
    0x7e0c_020a,
    0x7e06_0300,
];
/// v_lshrrev_b32 v4, 1, v4; v_lshrrev_b32 v5, 2, v5
const HALVE_X: u32 = 0x2c08_0881;
const QUARTER_Y: u32 = 0x2c0a_0a82;
/// image_store v[0:3], v[4:6], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_3D
const STORE_3D: [u32; 2] = [0xf020_0f10, 0x0000_0004];
/// image_load v[0:3], v[4:6], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_3D
const LOAD_3D: [u32; 2] = [0xf000_0f10, 0x0000_0004];
const RESOURCES_8: u32 = 0x1390;
const TYPE_3D: u32 = 0xa << 28;

fn binary(words: &[u32], user_data: Vec<u32>) -> ShaderBinary {
    let words = words.iter().chain(&[S_ENDPGM]);
    let mut registers = ShaderRegisters::compute(user_data);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES_8).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

fn run(words: &[u32], kind: u32) -> Result<(), String> {
    let user_data = vec![0, 0, 0, kind, 0, 0, 0, 0];
    let module = compile_dispatch(&binary(words, user_data.clone())).expect("compiles");
    let size = DispatchSize::Groups([5, 5, 1]);
    let checked = support::dispatch::run(&module, size, &user_data, |inputs| {
        if let Some(Err(message)) = support::validate(inputs.spirv) {
            panic!("{message}");
        }
    });
    checked.map_err(|error| error.to_string())
}

#[test]
fn threads_of_a_block_may_share_a_texel_through_a_shifted_coordinate() {
    // x / 2 and y / 4: the 2 x 4 blocks of threads store to one texel each.
    let words = [&PLACES[..], &[HALVE_X, QUARTER_Y], &STORE_3D].concat();
    run(&words, TYPE_3D).expect("a joint store");
    // The same through x alone: y still follows its axis, one store.
    let words = [&PLACES[..], &[HALVE_X], &STORE_3D].concat();
    run(&words, TYPE_3D).expect("a joint store");
}

#[test]
fn a_joint_store_may_meet_another_store_to_its_binding() {
    // Unordered on the console too (D1 step 2): approved, as nothing loads the image.
    let words = [&PLACES[..], &[HALVE_X], &STORE_3D, &PLACES[..], &STORE_3D].concat();
    run(&words, TYPE_3D).expect("two stores to one binding");
}

#[test]
fn a_joint_store_is_never_loaded_back() {
    let words = [&PLACES[..], &[HALVE_X], &LOAD_3D, &STORE_3D].concat();
    let error = run(&words, TYPE_3D).expect_err("a load of a shared texel");
    assert!(error.contains("texel that threads share"), "{error}");
}
