//! A T# each lane picks from a bindless table in a waterfall loop, as GTA VI's pixel programs
//! do (7666065): the module indexes an array of the table's T#s per lane. `llvm-mc
//! -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::pixel::exporting;
use shader::{ValueKind, compile};

/// The loop: each lane's entry is its v5; the T# is the table's (s[0:3]) entry at `v5 << 5`.
const WATERFALL: [u32; 16] = [
    0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
    0xbeac_047e, // s_mov_b64 s[44:45], exec
    0x7e44_0505, // v_readfirstlane_b32 s34, v5
    0x7d84_0a22, // v_cmp_eq_u32 vcc, s34, v5
    0xbeaa_246a, // s_and_saveexec_b64 s[42:43], vcc
    0x8f22_8522, // s_lshl_b32 s34, s34, 5
    0xf42c_0500, // s_buffer_load_dwordx8 s[20:27], s[0:3], s34
    0x4400_0000,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xf080_0f08, // image_sample v[6:9], v[2:3], s[20:27], s[4:7] dmask:0xf dim:2D
    0x0025_0602,
    0x8afe_6a2a, // s_andn2_b64 exec, s[42:43], vcc
    0xbf89_fff5, // s_cbranch_execnz to the v_readfirstlane_b32
    0xbefe_042c, // s_mov_b64 exec, s[44:45]
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x7e00_0306, // v_mov_b32 v0, v6
];

#[test]
fn a_t_sharp_picked_per_lane_from_a_table_is_an_element_of_an_array() {
    let compiled = compile(&exporting(&WATERFALL)).unwrap_or_else(|error| panic!("{error}"));
    let tables = &compiled.resources.table_images;
    assert_eq!(tables.len(), 1);
    let table = compiled
        .ir
        .value(tables[0].value)
        .expect("the table's value");
    assert!(
        matches!(table.kind, ValueKind::TableImage { .. }),
        "{table:?}"
    );
    assert!(compiled.resources.built_images.is_empty());
    assert!(support::spirv_val(&compiled.spirv), "spirv-val");
}

#[test]
fn eight_words_that_are_not_one_t_sharp_of_the_table_stay_refused() {
    // s_lshl_b32 s34, s34, 4: entries 16 bytes apart are not whole T#s.
    let mut words = WATERFALL;
    words[5] = 0x8f22_8422;
    let error = compile(&exporting(&words)).expect_err("refused");
    assert!(
        error.to_string().contains("depends on more than"),
        "{error}"
    );
}
