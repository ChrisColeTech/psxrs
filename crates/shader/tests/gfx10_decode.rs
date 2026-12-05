//! Every gfx10 class the decoder reads. The words are what `llvm-mc -mcpu=gfx1013` assembles
//! from the text beside them; the decoded record printed in LLVM's syntax must be that text.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::text;
use shader::disassemble_gfx10;
use shader::gfx10::{Control, Dimension, Instruction, Register, WaveSize};

fn one(wave: WaveSize, words: &[u32]) -> Instruction {
    let code: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let mut decoded =
        disassemble_gfx10(wave, &code).unwrap_or_else(|error| panic!("{words:08x?}: {error}"));
    assert_eq!(decoded.len(), 1, "{decoded:?}");
    assert_eq!(usize::from(decoded[0].dwords), words.len());
    decoded.remove(0)
}

fn check(cases: &[(&[u32], &str)]) {
    for (words, expected) in cases {
        assert_eq!(&text::print(&one(WaveSize::Wave64, words)), expected);
    }
}

#[test]
fn scalar_classes() {
    check(&[
        (
            &[0x9885_ff01, 0x1234_5678],
            "s_lshl4_add_u32 s5, s1, 0x12345678",
        ),
        (&[0x9486_6b08], "s_bfe_u64 s[6:7], s[8:9], vcc_hi"),
        (&[0x8f84_0200], "s_lshl_b64 s[4:5], s[0:1], s2"),
        (&[0x90fe_03c1], "s_lshr_b64 exec, -1, s3"),
        (&[0x8569_d07d], "s_cselect_b32 s105, null, -16"),
        (&[0xbe92_246a], "s_and_saveexec_b64 s[18:19], vcc"),
        (&[0xbefc_03f8], "s_mov_b32 m0, 0.15915494"),
        (&[0xbf04_c004], "s_cmp_lt_i32 s4, 64"),
        (&[0xbf88_001d], "s_cbranch_execz 29"),
        (&[0xbf8c_6122], "s_waitcnt vmcnt(18) expcnt(2) lgkmcnt(33)"),
        (&[0xbf90_0009], "s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)"),
        (&[0xbfa0_0003], "s_inst_prefetch 0x3"),
        (&[0xbf9f_0000], "s_code_end"),
    ]);
}

#[test]
fn scalar_memory() {
    check(&[
        (
            &[0xf421_41c4, 0xd600_0040],
            "s_buffer_load_dword s7, s[8:11], vcc_hi offset:0x40 glc dlc",
        ),
        (
            &[0xf430_0402, 0xfa00_0000],
            "s_buffer_load_dwordx16 s[16:31], s[4:7], null",
        ),
    ]);
    // s_load_dwordx4 s[0:3], s[12:13], -0x8: a signed count of bytes, and no register.
    let load = one(WaveSize::Wave64, &[0xf408_0006, 0xfa1f_fff8]);
    assert!(matches!(
        load.control,
        Control::ScalarMemory { offset: -8, .. }
    ));
    assert_eq!(load.sources[1].register, Register::Null);
    assert_eq!(load.sources[0].register, Register::Sgpr(12));
}

#[test]
fn short_vector_classes() {
    check(&[
        (&[0x3e0c_0269], "v_mac_f32_e32 v6, s105, v1"),
        (
            &[0x4000_0305, 0x44d9_eab8],
            "v_madmk_f32 v0, v5, 0x44d9eab8, v1",
        ),
        (
            &[0x4204_1a6a, 0x3f1d_4413],
            "v_madak_f32 v2, vcc_lo, v13, 0x3f1d4413",
        ),
        (&[0x0206_04f2], "v_cndmask_b32_e32 v3, 1.0, v2, vcc"),
        (&[0x5012_1c80], "v_add_co_ci_u32_e32 v9, vcc, 0, v14, vcc"),
        (&[0x7ed6_0501], "v_readfirstlane_b32 vcc_hi, v1"),
        (&[0x7c1a_26f2], "v_cmp_neq_f32_e32 vcc, 1.0, v19"),
        (&[0xc811_1601], "v_interp_p2_f32_e32 v4, v1, attr5.z"),
    ]);
    // v_cmpx_gt_u32 s8, v17 writes EXEC and no mask register.
    let compare = one(WaveSize::Wave64, &[0x7da8_2208]);
    assert!(compare.operation.writes_only_exec());
    assert_eq!((compare.destination, compare.carry), (None, None));
    assert_eq!(text::print(&compare), "v_cmpx_gt_u32_e32 s8, v17");
}

#[test]
fn sdwa_forms() {
    check(&[
        (
            &[0x1014_06f9, 0x8633_b530],
            "v_mul_f32_sdwa v10, -|v48|, s3 clamp mul:4 dst_sel:WORD_1 \
             dst_unused:UNUSED_PRESERVE src0_sel:BYTE_3 src1_sel:DWORD",
        ),
        (
            &[0x7e02_4ef9, 0x0024_0609],
            "v_log_f32_sdwa v1, |v9| dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:WORD_0",
        ),
        (
            &[0x7e26_02f9, 0x0006_0610],
            "v_mov_b32_sdwa v19, v16 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:DWORD",
        ),
        (
            &[0x7c08_06f9, 0x0686_8480],
            "v_cmp_gt_f32_sdwa s[4:5], 0, v3 src0_sel:DWORD src1_sel:DWORD",
        ),
        (
            &[0x7c08_06f9, 0x1601_0001],
            "v_cmp_gt_f32_sdwa vcc, v1, -v3 src0_sel:BYTE_1 src1_sel:DWORD",
        ),
    ]);
    // The same move with the absolute bit, which LLVM does not read (docs/waves/RDNA.md).
    let absolute = one(WaveSize::Wave64, &[0x7e26_02f9, 0x0026_0610]);
    let source = absolute.sources[0];
    assert_eq!(source.register, Register::Vgpr(16));
    assert_eq!((source.absolute, source.negate), (true, false));
}

#[test]
fn vop3_forms() {
    check(&[
        (
            &[0xd541_8104, 0x3c51_fe10, 0x4049_0fdb],
            "v_mad_f32 v4, -|s16|, 0x40490fdb, v20 clamp div:2",
        ),
        (
            &[0xd501_0003, 0x4028_06f2],
            "v_cndmask_b32_e64 v3, 1.0, -s3, s[10:11]",
        ),
        (
            &[0xd528_060e, 0x0032_1c80],
            "v_add_co_ci_u32_e64 v14, s[6:7], 0, v14, s[12:13]",
        ),
        (
            &[0xd56a_0001, 0x0202_00ff, 0xaaaa_aaab],
            "v_mul_hi_u32 v1, 0xaaaaaaab, v0",
        ),
        (&[0xd76f_0013, 0x041d_070f], "v_lshl_or_b32 v19, v15, 3, v7"),
        (
            &[0xd578_000e, 0x0412_0efd],
            "v_xor3_b32 v14, src_scc, v7, v4",
        ),
        (
            &[0xd52f_0001, 0x0201_e502],
            "v_cvt_pkrtz_f16_f32_e64 v1, v2, 1.0",
        ),
        // The unused third source as the console's compiler writes it.
        (
            &[0xd52f_0001, 0x0001_e502],
            "v_cvt_pkrtz_f16_f32_e64 v1, v2, 1.0",
        ),
    ]);
}

#[test]
fn buffers_and_exports() {
    check(&[
        (
            &[0xe008_ffff, 0x6a42_0408],
            "buffer_load_format_xyz v[4:6], v[8:9], s[8:11], vcc_lo idxen offen offset:4095 \
             glc slc dlc",
        ),
        (
            &[0xe070_1000, 0x8000_0001],
            "buffer_store_dword v0, v1, s[0:3], 0 offen",
        ),
        (
            &[0xe03c_1000, 0x8000_0001],
            "buffer_load_dwordx3 v[0:2], v1, s[0:3], 0 offen",
        ),
        (
            &[0xe038_0000, 0x7d01_0000],
            "buffer_load_dwordx4 v[0:3], off, s[4:7], null",
        ),
        (
            &[0xf800_0941, 0x0000_0003],
            "exp prim, v3, off, off, off done",
        ),
        (
            &[0xf800_1c0f, 0x0000_0200],
            "exp mrt0, v0, v0, v2, v2 done compr vm",
        ),
        (&[0xf800_0105, 0x0002_0001], "exp pos4, v1, off, v2, off"),
        (&[0xf800_03ff, 0x0403_0201], "exp param31, v1, v2, v3, v4"),
    ]);
}

#[test]
fn images_with_and_without_sequential_addresses() {
    check(&[
        (
            &[0xf080_0708, 0x0162_0004],
            "image_sample v[0:2], v[4:5], s[8:15], s[44:47] dmask:0x7 dim:SQ_RSRC_IMG_2D",
        ),
        (
            &[0xf280_3a92, 0x0162_0009, 0x0000_1e03],
            "image_sample v[0:1], [v9, v3, v30], s[8:15], s[44:47] dmask:0xa \
             dim:SQ_RSRC_IMG_3D unorm glc slc dlc",
        ),
        (
            &[0xf000_0128, 0x0000_0001],
            "image_load v0, v[1:3], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_2D_ARRAY",
        ),
        (
            &[0xf000_0120, 0x0000_0001],
            "image_load v0, v[1:2], s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D_ARRAY",
        ),
        (
            &[0xf020_0f38, 0x0000_0004],
            "image_store v[0:3], v[4:7], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D_MSAA_ARRAY",
        ),
    ]);
    let volume = one(WaveSize::Wave64, &[0xf280_3a92, 0x0162_0009, 0x0000_1e03]);
    let Control::Image(control) = volume.control else {
        panic!("{volume:?}");
    };
    assert_eq!(control.dimension, Dimension::D3);
    assert_eq!((control.addresses, control.non_sequential), (3, true));
}

#[test]
fn a_narrow_wave_has_one_dword_masks() {
    let cases: [(&[u32], &str); 3] = [
        (&[0x0206_04f2], "v_cndmask_b32_e32 v3, 1.0, v2, vcc_lo"),
        (
            &[0x7d84_00f9, 0x0686_8581],
            "v_cmp_eq_u32_sdwa s5, 1, v0 src0_sel:DWORD src1_sel:DWORD",
        ),
        (
            &[0xd501_0003, 0x002c_06f2],
            "v_cndmask_b32_e64 v3, 1.0, s3, s11",
        ),
    ];
    for (words, expected) in cases {
        assert_eq!(text::print(&one(WaveSize::Wave32, words)), expected);
    }
}
