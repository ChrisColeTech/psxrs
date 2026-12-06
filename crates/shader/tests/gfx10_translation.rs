//! What gfx10 encodes or defines differently from gfx7, as the translator takes it. The
//! operations themselves are in `gfx10_operations.rs`. `llvm-mc -mcpu=gfx1013` assembled the
//! words, except where a comment says otherwise.
#![allow(clippy::expect_used, clippy::panic)]

#[path = "support/dispatch.rs"]
mod dispatch;
mod gfx10_support;

use gfx10_support::pixel::{EXPORT_ONE, S_ENDPGM, agree, exporting, pixel, refused};
use shader::{
    Error, Input, Interpolation, ShaderStage, ValueKind, WordPath, compile, compile_dispatch,
};

const S_CODE_END: u32 = 0xbf9f_0000;
/// exp mrt0, v0, v1, v2, v3 done vm
const EXPORT_ALL: [u32; 2] = [0xf800_180f, 0x0302_0100];

#[test]
fn scalar_load_offsets_are_in_bytes() {
    // s_load_dwordx4 s[4:7], s[0:1], 0x10; s_buffer_load_dword s8, s[4:7], 0x18; v0 = s8.
    let program = agree(&[
        0xf408_0100,
        0xfa00_0010,
        0xf420_0202,
        0xfa00_0018,
        0x7e00_0208,
    ]);
    let plan = &program.compiled.resources;
    // Sixteen bytes on is dword 4 of the table.
    let expected = WordPath {
        register: 0,
        hops: vec![4],
    };
    assert_eq!(plan.buffers[0].location, expected);
    let has = |word| {
        let values = &program.compiled.ir.values;
        values
            .iter()
            .any(|value| value.kind == ValueKind::Constant(word))
    };
    assert!(has(6), "the buffer is read at dword 6");
    // s_buffer_load_dword s8, s[0:3], s4: a register of bytes, and no constant.
    agree(&[0xf420_0200, 0x0800_0000, 0x7e00_0208]);
    // ..., s4 offset:0x8: the register and the constant added (`gfx10_scalar_loads`).
    agree(&[0xf420_0200, 0x0800_0008, 0x7e00_0208]);
    // ..., 0x6 (not a whole dword), then null glc; s_load_dwordx4 s[0:3], s[12:13], -0x8.
    // A table load at a register's offset is in `gfx10_fetch.rs`.
    for (words, field, part) in [
        ([0xf420_0200, 0xfa00_0006], "operand", "6 bytes"),
        ([0xf421_0200, 0xfa00_0000], "buffer flags", "glc"),
        ([0xf408_0006, 0xfa1f_fff8], "operand", "-8 bytes"),
    ] {
        let (found, text) = refused(&words);
        assert_eq!(found, field, "{text}");
        assert!(text.contains(part), "{text}");
    }
}

#[test]
fn vcc_halves_are_loaded_as_words() {
    // s_buffer_load_dwordx2 vcc, s[0:3], 0x8; v0 = vcc_lo, and again v0 = vcc_hi.
    agree(&[0xf424_1a80, 0xfa00_0008, 0x7e00_026a]);
    agree(&[0xf424_1a80, 0xfa00_0008, 0x7e00_026b]);
    // s_buffer_load_dword vcc_hi, s[0:3], 0x40; v0 = vcc_hi.
    agree(&[0xf420_1ac0, 0xfa00_0040, 0x7e00_026b]);
}

/// A word in the high half of a mask's register pair leaves no mask, and a mask leaves no
/// word there.
#[test]
fn a_mask_and_a_word_do_not_share_a_register_pair() {
    let compare = 0x7c08_0702; // v_cmp_gt_f32 vcc, v2, v3
    let pick = 0x0200_0702; // v_cndmask_b32 v0, v2, v3, vcc
    agree(&[compare, pick]);
    // With s_mov_b32 vcc_hi, 0 between them, vcc is no longer the compare's mask.
    let cases: [&[u32]; 3] = [
        &[compare, 0xbeeb_0380, pick],
        // v_cmp_gt_f32_sdwa s[4:5], v2, v3; s_mov_b32 s5, 0; v_cndmask v0, v2, v3, s[4:5]
        &[
            0x7c08_06f9,
            0x0606_8402,
            0xbe85_0380,
            0xd501_0000,
            0x0012_0702,
        ],
        // s_mov_b32 vcc_hi, 0; v_cmp_gt_f32 vcc, v2, v3; v_mov_b32 v0, vcc_hi
        &[0xbeeb_0380, compare, 0x7e00_026b],
    ];
    for body in cases {
        let error = compile(&exporting(body)).expect_err("no mask, or no word");
        assert!(error.to_string().contains("nothing has written"), "{error}");
    }
}

#[test]
fn operands_and_forms_without_a_rule_are_refused() {
    for (words, field, part) in [
        // v_mul_f32_sdwa v0, -v0, v1 src0_sel:WORD_1: which bit a float modifier on a part
        // flips is not settled (`gfx10_support/sdwa_cases.rs` has the selects that have a rule).
        (&[0x1000_02f9, 0x0615_0600][..], "SDWA", "a float modifier"),
        // s_mov_b32 null, s0
        (&[0xbefd_0300], "operand", "null register"),
        // exp pos1, off, off, v8, off, then a primitive export outside a mesh program
        (
            &[0xf800_00d4, 0x0008_0000],
            "layer export",
            "position export 1",
        ),
        (&[0xf800_0941, 0], "export target", "outside a mesh program"),
        // s_sendmsg sendmsg(MSG_GS_ALLOC_REQ) outside a mesh program
        (&[0xbf90_0009], "operand", "in a Pixel program has no rule"),
    ] {
        let (found, text) = refused(words);
        assert_eq!(found, field, "{text}");
        assert!(text.contains(part), "{text}");
    }
}

/// `v_interp_mov_f32` from P0 is the first vertex's value: a flat attribute. P10 and P20 are
/// refused by name.
#[test]
fn an_attribute_moved_from_the_first_vertex_is_flat() {
    // s_mov_b32 m0, s16; v_interp_mov_f32 v0, p0, attr0.y
    let program = agree(&[0xbefc_0310, 0xc802_0102]);
    let flat = |kind: &ValueKind| {
        let mode = Interpolation::Flat;
        let wanted = ValueKind::Attribute {
            index: 0,
            channel: 1,
            mode,
        };
        *kind == wanted
    };
    let values = program.compiled.ir.values.iter();
    assert!(values.map(|value| &value.kind).any(flat));
    // `Decoration::Flat` (14) on the input.
    let decorated = program
        .compiled
        .spirv
        .windows(3)
        .any(|words| words[0] == (3 << 16 | 71) && words[2] == 14);
    assert!(decorated, "no Flat decoration");
    // v_interp_mov_f32 v0, p10, attr0.y
    let (field, text) = refused(&[0xc802_0100]);
    assert_eq!(field, "interpolation", "{text}");
    assert!(text.contains("only P0"), "{text}");
}

#[test]
fn interpolation_hints_and_padding() {
    // s_inst_prefetch, s_waitcnt on every counter, s_mov_b32 m0, s16 (the primitive mask, the
    // register after the user data), then attribute 3's z. s_mov_b32's words: llvm-mc's for
    // s32, with 16 as the source.
    let start = [0xbfa0_0003, 0xbf8c_6122, 0xbefc_0310];
    let pair = [0xc808_0e00, 0xc809_0e01, 0x7e00_0302];
    let program = agree(&[&start[..], &pair].concat());
    let attributes = program.compiled.ir.values.iter();
    let attribute = |kind: &ValueKind| {
        matches!(
            kind,
            ValueKind::Attribute {
                index: 3,
                channel: 2,
                ..
            }
        )
    };
    assert!(attributes.map(|value| &value.kind).any(attribute));
    // Padding after the end is dropped. Anything else there, or no end at all, is refused,
    // and padding that is reached is never translated.
    let whole = [&EXPORT_ALL[..], &[S_ENDPGM]].concat();
    let body = [0x7e00_02f2, 0x7e02_02f2, 0x7e04_02f2, 0x7e06_02f2];
    let plain = compile(&pixel(&[&body[..], &whole].concat(), 0)).expect("compiles");
    let padded = [&body[..], &whole, &[S_CODE_END; 3]].concat();
    assert_eq!(compile(&pixel(&padded, 0)).expect("compiles"), plain);
    for (tail, field) in [
        (&[S_ENDPGM, S_CODE_END, 0xbf80_0000][..], "padding"),
        (&[S_CODE_END][..], "padding"),
        (&[S_CODE_END, S_ENDPGM][..], "translation"),
    ] {
        let words = [&body[..], &EXPORT_ALL, tail].concat();
        match compile(&pixel(&words, 0)) {
            Err(Error::Decode { field: found, .. }) => assert_eq!(found, field),
            other => panic!("{tail:08x?}: {other:?}"),
        }
    }
}

/// A buffer that is never stored to is `NonWritable`, as Vulkan requires of a graphics stage.
/// One that is stored to is not.
#[test]
fn only_a_buffer_that_is_never_stored_to_is_marked_read_only() {
    // OpDecorate <id> NonWritable: three words, opcode 71, decoration 24.
    let read_only = |spirv: &[u32]| {
        let decorations = spirv.windows(3);
        decorations
            .filter(|words| words[0] == 3 << 16 | 71 && words[2] == 24)
            .count()
    };
    // s_buffer_load_dword s8, s[0:3], s4; v0 = s8.
    let read = agree(&[0xf420_0200, 0x0800_0000, 0x7e00_0208]);
    assert_eq!(read_only(&read.compiled.spirv), 1);
    // The first slice: v_lshlrev_b32 v1, 2, v0; buffer_store_dword v0, v1, s[0:3], 0 offen.
    let mut store = pixel(&[0x3402_0082, 0xe070_1000, 0x8000_0001, S_ENDPGM], 4);
    store.stage = ShaderStage::Compute;
    let module = compile_dispatch(&store).expect("compiles");
    let spirv = dispatch::spirv(&module, &store.registers.user_sgprs);
    assert_eq!(read_only(&spirv), 0);
}

/// Dword loads through a V# (GTA VI's vertex pulling) read a buffer of the draw; so does a
/// load with no address (neither `offen` nor `idxen`), at its offsets alone. Before batch 11
/// that one read its V# from the wrong source and was refused.
#[test]
fn dword_loads_read_a_buffer() {
    // v_mov_b32 v1, 0; buffer_load_dword(x3) v0(-v2), v1, s[0:3], 0 offen
    for load in [0xe030_1000, 0xe03c_1000] {
        let words = [
            &[0x7e02_0280, load, 0x8000_0001],
            &EXPORT_ONE[..],
            &[S_ENDPGM],
        ]
        .concat();
        let compiled = compile(&pixel(&words, 4)).expect("compiles");
        assert_eq!(compiled.resources.buffers.len(), 1, "{load:#x}");
    }
    let off = [&[0xe030_0000, 0x8000_0001], &EXPORT_ONE[..], &[S_ENDPGM]].concat();
    let compiled = compile(&pixel(&off, 4)).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(compiled.resources.buffers.len(), 1);
}

/// gfx7 has sixteen user-data words. The mask register follows the last one here too.
#[test]
fn a_pixel_program_has_up_to_thirty_two_user_words() {
    // s_mov_b32 m0, s32; v_mov_b32 v0, s31
    let words = [&[0xbefc_0320, 0x7e00_021f], &EXPORT_ONE[..], &[S_ENDPGM]].concat();
    let program = compile(&pixel(&words, 32)).expect("compiles").ir;
    let has = |kind| program.values.iter().any(|value| value.kind == kind);
    assert!(has(ValueKind::UserData(31)));
    assert!(has(ValueKind::Input(Input::PrimitiveMask)));
}
