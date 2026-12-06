//! An S# each lane picks from a bindless table of S#s, beside its T# from a table of T#s, in a
//! waterfall loop, as GTA VI's pixel programs do (`shaders.rpf@3287025`, the live stop at
//! 696 s): the module indexes an array of the table's S#s per lane, at the entry the T# is
//! picked by (that path is checked on the device, `gpu gfx10_table_images`), and past the
//! table's whole S#s at their count, where the renderer binds a sampler of zeros (the console
//! reads past a scalar load's range as 0). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::loaded_values::Thread;
use gfx10_support::pixel::exporting;
use shader::{CompiledShader, ValueKind, compile};

/// Each lane's entry is its v5: the T# is the table in s[0:3]'s entry at `v5 << 5`, the S#
/// the table in s[8:11]'s entry at `v5 << 4`.
const WATERFALL: [u32; 19] = [
    0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
    0xbeac_047e, // s_mov_b64 s[44:45], exec
    0x7e44_0505, // v_readfirstlane_b32 s34, v5
    0x7d84_0a22, // v_cmp_eq_u32 vcc, s34, v5
    0xbeaa_246a, // s_and_saveexec_b64 s[42:43], vcc
    0x8f23_8422, // s_lshl_b32 s35, s34, 4
    0x8f22_8522, // s_lshl_b32 s34, s34, 5
    0xf42c_0500, // s_buffer_load_dwordx8 s[20:27], s[0:3], s34
    0x4400_0000,
    0xf428_0704, // s_buffer_load_dwordx4 s[28:31], s[8:11], s35
    0x4600_0000,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xf080_0f08, // image_sample v[6:9], v[2:3], s[20:27], s[28:31] dmask:0xf dim:2D
    0x00e5_0602,
    0x8afe_6a2a, // s_andn2_b64 exec, s[42:43], vcc
    0xbf89_fff2, // s_cbranch_execnz to the v_readfirstlane_b32
    0xbefe_042c, // s_mov_b64 exec, s[44:45]
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x7e00_0306, // v_mov_b32 v0, v6
];

fn compiled() -> CompiledShader {
    compile(&exporting(&WATERFALL)).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn an_s_sharp_picked_per_lane_from_a_table_is_an_element_of_an_array() {
    let compiled = compiled();
    let [images] = compiled.resources.table_images.as_slice() else {
        panic!("{:?}", compiled.resources.table_images);
    };
    let [samplers] = compiled.resources.table_samplers.as_slice() else {
        panic!("{:?}", compiled.resources.table_samplers);
    };
    assert!(compiled.resources.built.is_empty());
    let kind = |id| compiled.ir.value(id).expect("a value").kind.clone();
    let (ValueKind::TableImage { index: image, .. }, ValueKind::TableSampler(_, sampler)) =
        (kind(images.value), kind(samplers.value))
    else {
        panic!("not tables");
    };
    // Each is `entry < count ? entry : count`, with the same entry.
    let (
        ValueKind::Select {
            condition,
            if_true: image_entry,
            ..
        },
        ValueKind::Select {
            if_true: entry,
            if_false: count,
            ..
        },
    ) = (kind(image), kind(sampler))
    else {
        panic!("not selects");
    };
    assert_eq!(entry, image_entry);
    assert!(matches!(kind(condition), ValueKind::Compare { .. }));
    // The count of whole S#s, for tables of each shape (s[8:11]: base, stride, records).
    let memory = |_| 0;
    for (stride, records, wanted) in [(0, 64, 4), (0, 70, 4), (16, 5, 5), (4, 9, 2), (0, 0, 0)] {
        let mut user = [0; 16];
        user[9] = stride << 16;
        user[10] = records;
        let found = Thread::new(&compiled.ir, 0, (&user, &[]), &memory).at(count);
        assert_eq!(found, wanted, "stride {stride}, records {records}");
    }
    assert!(support::spirv_val(&compiled.spirv), "spirv-val");
}
