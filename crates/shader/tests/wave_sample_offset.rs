//! `image_sample_lz_o` in the wave model (docs/waves/M7.md §17): the offset register before
//! the coordinates holds a constant packed texel offset, emitted as SPIR-V's `ConstOffset`; a
//! computed offset is refused by name because SPIR-V has only the constant form.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::compile_wave;
use support::wave_images::{IMAGE_RESOURCES, SAMPLE_LZ_O, STORE};
use support::wave_programs::program;

/// `v_mov_b32 v1, 0x101` (x and y offset +1), the texel's integer coordinates, then
/// `image_sample_lz_o v[4:7], v[1:3], s[4:11], s[12:15] dmask:0xf`.
fn offset_sample() -> Vec<u32> {
    vec![
        0x7e02_02ff, // v_mov_b32 v1, <literal>
        0x0000_0101,
        0x3604_0087, // v_and_b32 v2, 7, v0
        0x2c06_0083, // v_lshrrev_b32 v3, 3, v0
    ]
    .into_iter()
    .chain(SAMPLE_LZ_O)
    .chain(STORE)
    .collect()
}

#[test]
fn a_constant_offset_sample_compiles() {
    let binary = program(&offset_sample(), vec![0; 16]);
    let module = compile_wave(&binary, IMAGE_RESOURCES).expect("compiles");
    assert_eq!(module.images.len(), 1);
    support::spirv_val(&module.spirv);
}

#[test]
fn an_offset_that_is_not_a_constant_is_refused() {
    let mut words = offset_sample();
    words[0] = 0x7e02_0200; // v_mov_b32 v1, v0: a lane's own value, not a constant
    let binary = program(&words, vec![0; 16]);
    let error = compile_wave(&binary, IMAGE_RESOURCES).expect_err("refused");
    let text = error.to_string();
    assert!(text.contains("texel offset"), "{text}");
}
