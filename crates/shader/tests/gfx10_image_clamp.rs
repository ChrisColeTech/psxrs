//! gfx10 samples that clamp their level (`_cl`): the clamp is the last address, after the
//! coordinates, and the module passes it as `MinLod`. Each form is compared with the
//! interpreter, whose texture hashes every address register in order, in 64 worlds, and
//! passes `spirv-val`. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::compare::Program;
use gfx10_support::pixel::{S_ENDPGM, pixel};
use gfx10_support::world::World;
use shader::ValueKind;

/// exp mrt0, v0, v1, v2, v3 done vm
const EXPORT_FOUR: [u32; 2] = [0xf800_180f, 0x0302_0100];
/// v_mov_b32 v1, 0x103 (texel offset x 3, y 1); v5, v2; v6, v3; v7, v4; v8, v2; v9, v3.
const FILL: [u32; 7] = [
    0x7e02_02ff,
    0x0000_0103,
    0x7e0a_0302,
    0x7e0c_0303,
    0x7e0e_0304,
    0x7e10_0302,
    0x7e12_0303,
];

/// image_sample_d_cl v[0:3], v[2:8]; image_sample_cl v[0:3], v[2:4]; image_sample_b_cl
/// v[0:3], v[2:5] (dmask 0xf); image_sample_c_b_cl_o v0, v[1:6] (dmask 0x1); and
/// image_sample_d_cl with [v5, v2, v7, v3, v4, v8, v9] (NSA); all 2D, s[0:7], s[8:11].
const FORMS: [&[u32]; 5] = [
    &[0xf08c_0f08, 0x0040_0002],
    &[0xf084_0f08, 0x0040_0002],
    &[0xf098_0f08, 0x0040_0002],
    &[0xf0f8_0108, 0x0040_0001],
    &[0xf08c_0f0c, 0x0040_0005, 0x0403_0702, 0x0000_0908],
];

#[test]
fn a_clamped_sample_reads_the_clamp_last_and_passes_it_as_min_lod() {
    for image in FORMS {
        let words = [&FILL[..], image, &EXPORT_FOUR, &[S_ENDPGM]].concat();
        let program = Program::new(pixel(&words, 16));
        for seed in 0..64 {
            let compared = program.compare(&World::new(seed, 16));
            compared.unwrap_or_else(|text| panic!("{image:08x?}, seed {seed}: {text}"));
        }
        let ir = &program.compiled.ir;
        let clamped = ir
            .values
            .iter()
            .any(|value| matches!(value.kind, ValueKind::Sample { clamp: Some(_), .. }));
        assert!(clamped, "{image:08x?}");
        support::spirv_val(&program.compiled.spirv);
    }
}
