//! Descriptors the draw works out from more than consecutive draw words: a T# loaded from a
//! bindless table at an offset read from a constant buffer (GTA VI's `shaders.rpf@34afc43`),
//! and an S# built inside a block. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use std::collections::HashMap;

use gfx10_support::pixel::agree;
use shader::{Error, ImageShape};

const WAIT: u32 = 0xbf8c_c07f;

/// ```text
/// s_load_dwordx4 s[4:7], s[2:3], 0x540         the constant buffer's V#, from a table
/// s_buffer_load_dword vcc_lo, s[4:7], s11      the texture's number, at a user word's bytes
/// s_lshl_b32 vcc_lo, vcc_lo, 5                 32 bytes a T#
/// s_load_dwordx4 s[0:3], s[0:1], 0x10          the bindless table's V#
/// s_buffer_load_dwordx8 s[16:23], s[0:3], vcc_lo
/// s_movk_i32 s24, 0x400; s_bfm_b32 s25, 12, 12; s_mov_b64 s[26:27], 0xa500000
/// image_sample_lz v0, v[2:3], s[16:23], s[24:27] dmask:0x1 dim:SQ_RSRC_IMG_2D
/// ```
const BINDLESS: [u32; 17] = [
    0xf408_0101,
    0xfa00_0540,
    0xf420_1a82,
    0x1600_0000,
    WAIT,
    0x8f6a_856a,
    0xf408_0000,
    0xfa00_0010,
    WAIT,
    0xf42c_0400,
    0xd400_0000,
    0xb018_0400,
    0x9219_8c8c,
    0xbe9a_04ff,
    0x0a50_0000,
    0xf09c_0108,
    0x00c4_0002,
];

/// The memory of one draw: the tables, the constant buffer and the bindless table.
fn memory(records: u32) -> (Vec<u32>, HashMap<u64, u32>) {
    let mut user_data = vec![0; 16];
    user_data[0] = 0x3_0000; // s[0:1]: the table with the bindless table's V#
    user_data[2] = 0x1_0000; // s[2:3]: the table with the constant buffer's V#
    user_data[11] = 8; // the byte the texture's number is at
    let mut words = HashMap::new();
    let mut put = |address: u64, values: &[u32]| {
        for (index, value) in (0..).zip(values) {
            words.insert(address + 4 * index, *value);
        }
    };
    put(0x1_0540, &[0x2_0000, 0, 0x100, 0x3000_5004]);
    put(0x2_0008, &[3]);
    put(0x3_0010, &[0x4_0000, 0, records, 0x3000_5004]);
    let t_sharp: Vec<u32> = (1..=8).map(|word| 0x1111_1111 * word).collect();
    put(0x4_0000 + 3 * 32, &t_sharp);
    (user_data, words)
}

#[test]
fn a_t_sharp_from_a_bindless_table_is_worked_out_by_the_draw() {
    let program = agree(&BINDLESS);
    let plan = &program.compiled.resources;
    assert!(plan.images.is_empty(), "{plan:?}");
    assert_eq!(plan.built_images.len(), 1, "{plan:?}");
    assert_eq!(plan.built_images[0].shape, ImageShape::Plane);
    assert_eq!(plan.built.len(), 1, "the S#: {plan:?}");
    support::spirv_val(&program.compiled.spirv);

    let (user_data, memory) = memory(0x400);
    let mut read = |address: u64| memory.get(&address).copied().or(Some(0));
    let words = program.compiled.built_images(&user_data, &mut read);
    let expected: [u32; 8] = core::array::from_fn(|word| 0x1111_1111 * (word as u32 + 1));
    assert_eq!(words.expect("the T#"), [expected]);
    let mut read = |address: u64| memory.get(&address).copied().or(Some(0));
    let sampler = program.compiled.built_descriptors(&user_data, &mut read);
    assert_eq!(
        sampler.expect("the S#"),
        [[0x400, 0xff_f000, 0x0a50_0000, 0]]
    );
}

/// `BINDLESS` with the number loaded and shifted inside a block (`s_and_saveexec_b64`,
/// `s_cbranch_execz 14`) into s12, which held a user word: the offset is a select on the
/// block's predicate, which the sample in that block sees written.
const BINDLESS_IN_BLOCK: [u32; 23] = [
    0xf408_0101,
    0xfa00_0540,
    0xf408_0000,
    0xfa00_0010,
    0x7e00_0280,
    0x7c02_04f0,
    0xbe9e_246a,
    0xbf88_000e,
    WAIT,
    0xf420_0302,
    0x1600_0000,
    WAIT,
    0x8f0c_850c,
    0xf42c_0400,
    0x1800_0000,
    0xb018_0400,
    0x9219_8c8c,
    0xbe9a_04ff,
    0x0a50_0000,
    WAIT,
    0xf09c_0108,
    0x00c4_0002,
    0x88fe_1e7e,
];

#[test]
fn a_t_sharp_at_an_offset_loaded_in_a_block_is_worked_out() {
    let program = agree(&BINDLESS_IN_BLOCK);
    assert_eq!(program.compiled.resources.built_images.len(), 1);
    support::spirv_val(&program.compiled.spirv);
    let (user_data, memory) = memory(0x400);
    let mut read = |address: u64| memory.get(&address).copied().or(Some(0));
    let words = program.compiled.built_images(&user_data, &mut read);
    let expected: [u32; 8] = core::array::from_fn(|word| 0x1111_1111 * (word as u32 + 1));
    assert_eq!(words.expect("the T#"), [expected]);
}

/// A scalar buffer load past the V#'s record count reads 0, as the console's does.
#[test]
fn words_of_a_t_sharp_past_the_tables_records_are_zero() {
    let program = agree(&BINDLESS);
    // Records (bytes) end four words into the T#.
    let (user_data, memory) = memory(3 * 32 + 16);
    let mut read = |address: u64| memory.get(&address).copied().or(Some(0));
    let words = program.compiled.built_images(&user_data, &mut read);
    let low: [u32; 4] = core::array::from_fn(|word| 0x1111_1111 * (word as u32 + 1));
    assert_eq!(
        words.expect("the T#"),
        [[low[0], low[1], low[2], low[3], 0, 0, 0, 0]]
    );
    // Unmapped memory is refused by its address, not read as anything.
    let error = program.compiled.built_images(&user_data, &mut |_| None);
    let error = error.expect_err("unmapped");
    assert!(matches!(error, Error::UnmappedAddress(_)), "{error}");
}

/// `v_cmp_lt_f32 vcc, 0.5, v2`, `s_and_saveexec_b64 s[30:31], vcc`, `s_cbranch_execz 6`,
/// then the S# built in s[8:11] (which held user words) and `image_sample_lz v0, v[2:3],
/// s[0:7], s[8:11]` in that block, `s_or_b64 exec, exec, s[30:31]` after it.
const BLOCK: [u32; 12] = [
    0x7e00_0280,
    0x7c02_04f0,
    0xbe9e_246a,
    0xbf88_0006,
    0xb008_0400,
    0x9209_8c8c,
    0xbe8a_04ff,
    0x0a50_0000,
    0xf09c_0108,
    0x0040_0002,
    0x88fe_1e7e,
    WAIT,
];
const SAMPLE: [u32; 2] = [0xf09c_0108, 0x0040_0002];

#[test]
fn an_s_sharp_built_in_a_block_is_what_that_block_sees() {
    let program = agree(&BLOCK);
    let plan = &program.compiled.resources;
    assert!(
        plan.samplers.is_empty() && plan.built.len() == 1,
        "{plan:?}"
    );
    let mut read = |address: u64| panic!("nothing is read: {address:#x}");
    let words = program.compiled.built_descriptors(&[0; 16], &mut read);
    assert_eq!(words.expect("the S#"), [[0x400, 0xff_f000, 0x0a50_0000, 0]]);
    support::spirv_val(&program.compiled.spirv);

    // After the block a lane that skipped it may see the user words while the wave holds the
    // S# (`kept_words/wave_words.rs`): the register is a select on the wave's vote, the S#
    // isn't one draw word, so the sample is translated for each leaf (`image/phi_leaves.rs`),
    // the user words and the built S#, and the lane keeps the wave's.
    let after = agree(&[&BLOCK[..], &SAMPLE].concat());
    let plan = &after.compiled.resources;
    assert_eq!(
        plan.samplers.len() + plan.built.len(),
        2,
        "one S# a leaf: {plan:?}"
    );
    support::spirv_val(&after.compiled.spirv);
}
