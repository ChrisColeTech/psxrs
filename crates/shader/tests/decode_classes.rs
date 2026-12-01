//! Every instruction class decodes machine code produced by `llvm-mc -arch=amdgcn -mcpu=bonaire`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Class, Control, Error, Generation, Instruction, Operand, disassemble, mnemonic};

fn one(words: &[u32]) -> Instruction {
    let decoded = disassemble(Generation::Gfx7, &support::bytes(words)).expect("decodes");
    assert_eq!(decoded.len(), 1, "{decoded:?}");
    assert_eq!(usize::from(decoded[0].dwords), words.len());
    decoded[0]
}

#[test]
fn scalar_classes() {
    let add = one(&[0x8005_0201]); // s_add_u32 s5, s1, s2
    assert_eq!((add.class, add.opcode), (Class::Sop2, 0));
    assert_eq!(add.destination, Operand::Sgpr(5));
    assert_eq!(add.sources[..2], [Operand::Sgpr(1), Operand::Sgpr(2)]);

    let and = one(&[0x8703_ff04, 0x1234_5678]); // s_and_b32 s3, s4, 0x12345678
    assert_eq!((and.class, and.opcode), (Class::Sop2, 14));
    assert_eq!(and.sources[1], Operand::Constant(0x1234_5678));

    let movk = one(&[0xb007_1234]); // s_movk_i32 s7, 0x1234
    assert_eq!((movk.class, movk.opcode), (Class::Sopk, 0));
    assert_eq!(movk.destination, Operand::Sgpr(7));
    assert_eq!(movk.control, Control::Immediate(0x1234));

    let compare = one(&[0xbf00_0201]); // s_cmp_eq_i32 s1, s2
    assert_eq!((compare.class, compare.opcode), (Class::Sopc, 0));
    assert_eq!(compare.sources[..2], [Operand::Sgpr(1), Operand::Sgpr(2)]);

    let branch = one(&[0xbf84_0008]); // s_cbranch_scc0 8
    assert_eq!((branch.class, branch.opcode), (Class::Sopp, 4));
    assert_eq!(branch.control, Control::Immediate(8));

    let mov = one(&[0xbefc_030c]); // s_mov_b32 m0, s12
    assert_eq!((mov.class, mov.opcode), (Class::Sop1, 3));
    assert_eq!(
        (mov.destination, mov.sources[0]),
        (Operand::M0, Operand::Sgpr(12))
    );
    assert_eq!(mov.mnemonic(), "s_mov_b32");
}

#[test]
fn scalar_memory_reads() {
    let wide = one(&[0xc0c8_0310]); // s_load_dwordx8 s[16:23], s[2:3], 0x10
    assert_eq!((wide.class, wide.opcode), (Class::Smrd, 3));
    assert_eq!(wide.destination, Operand::Sgpr(16));
    assert_eq!(
        wide.sources[..2],
        [Operand::Sgpr(2), Operand::Constant(0x10)]
    );

    let indexed = one(&[0xc002_0609]); // s_load_dword s4, s[6:7], s9
    assert_eq!((indexed.class, indexed.opcode), (Class::Smrd, 0));
    assert_eq!(indexed.sources[..2], [Operand::Sgpr(6), Operand::Sgpr(9)]);
}

#[test]
fn vector_classes_share_one_opcode_space() {
    let short = one(&[0x7c02_0501]); // v_cmp_lt_f32 vcc, v1, v2
    assert_eq!((short.class, short.opcode), (Class::Vop, 1));
    assert_eq!(short.destination, Operand::VccLo);
    assert_eq!(short.sources[..2], [Operand::Vgpr(1), Operand::Vgpr(2)]);

    let long = one(&[0xd008_000a, 0x0002_0501]); // v_cmp_gt_f32 s[10:11], v1, v2
    assert_eq!((long.class, long.opcode), (Class::Vop, 4));
    assert_eq!(long.destination, Operand::Sgpr(10));

    let literal = one(&[0x0606_04ff, 0x4049_0fdb]); // v_add_f32 v3, 0x40490fdb, v2
    assert_eq!(literal.opcode, 259);
    assert_eq!(literal.sources[0], Operand::Constant(0x4049_0fdb));
    assert_eq!(literal.mnemonic(), "v_add_f32");

    let constant = one(&[0x4002_0702, 0x3fc0_0000]); // v_madmk_f32 v1, v2, 0x3fc00000, v3
    assert_eq!(constant.opcode, 288);
    assert_eq!(
        constant.sources[..3],
        [
            Operand::Vgpr(2),
            Operand::Vgpr(3),
            Operand::Constant(0x3fc0_0000)
        ]
    );

    let negative = one(&[0x0608_04c5]); // v_add_f32 v4, -5, v2
    assert_eq!(
        negative.sources[0],
        Operand::Constant((-5_i32).cast_unsigned())
    );

    let modified = one(&[0xd208_0104, 0x4002_0501]); // v_sub_f32 v4, |v1|, -v2
    assert_eq!(modified.opcode, 260);
    let expected = Control::Modifiers {
        absolute: 0b001,
        negate: 0b010,
        clamp: false,
        output: 0,
    };
    assert_eq!(modified.control, expected);

    let unary = one(&[0x7e02_0d01]); // v_cvt_f32_u32 v1, v1
    assert_eq!((unary.opcode, unary.destination), (390, Operand::Vgpr(1)));

    let flat = one(&[0xc826_0e02]); // v_interp_mov_f32 v9, p0, attr3.z
    assert_eq!((flat.class, flat.opcode), (Class::Vintrp, 2));
    assert_eq!(flat.destination, Operand::Vgpr(9));
    let expected = Control::Interpolate {
        attribute: 3,
        channel: 2,
    };
    assert_eq!(flat.control, expected);
}

#[test]
fn memory_and_export_classes() {
    // tbuffer_load_format_xyzw v[4:7], v0, s[8:11], dfmt:10, nfmt:7, 0 idxen
    let typed = one(&[0xebd3_2000, 0x8002_0400]);
    assert_eq!((typed.class, typed.opcode), (Class::Mtbuf, 3));
    assert_eq!(typed.destination, Operand::Vgpr(4));
    assert_eq!(typed.sources[1], Operand::Sgpr(8));
    let Control::Buffer(control) = typed.control else {
        panic!("{typed:?}");
    };
    assert_eq!((control.data_format, control.number_format), (10, 7));
    assert!(control.index_enable && !control.offset_enable);

    // buffer_load_dword v5, v6, s[12:15], s3 idxen offset:20
    let load = one(&[0xe030_2014, 0x0303_0506]);
    assert_eq!((load.class, load.opcode), (Class::Mubuf, 12));
    assert_eq!(load.destination, Operand::Vgpr(5));
    let sources = [Operand::Vgpr(6), Operand::Sgpr(12), Operand::Sgpr(3)];
    assert_eq!(load.sources[..3], sources);
    assert!(matches!(load.control, Control::Buffer(c) if c.offset == 20 && c.index_enable));

    let shared = one(&[0xd8d8_0010, 0x0700_0008]); // ds_read_b32 v7, v8 offset:16
    assert_eq!((shared.class, shared.opcode), (Class::Ds, 54));
    assert_eq!(
        (shared.destination, shared.sources[0]),
        (Operand::Vgpr(7), Operand::Vgpr(8))
    );
    assert_eq!(shared.control, Control::Immediate(16));

    // image_sample_lz v[8:10], v[1:2], s[16:23], s[24:27] dmask:0x7 r128
    let sample = one(&[0xf09c_8700, 0x00c4_0801]);
    assert_eq!((sample.class, sample.opcode), (Class::Mimg, 39));
    let sources = [Operand::Vgpr(1), Operand::Sgpr(16), Operand::Sgpr(24)];
    assert_eq!(sample.sources[..3], sources);
    assert!(matches!(sample.control, Control::Image(c) if c.data_mask == 7 && c.short_descriptor));

    let export = one(&[0xf800_08cf, 0x0605_0403]); // exp pos0 v3, v4, v5, v6 done
    assert_eq!(export.class, Class::Exp);
    let registers = [3, 4, 5, 6].map(Operand::Vgpr);
    assert_eq!(export.sources, registers);
    assert!(matches!(export.control, Control::Export(c) if c.target == 12 && c.done));
}

#[test]
fn malformed_code_names_offset_and_field() {
    let unknown = disassemble(Generation::Gfx7, &support::bytes(&[S_ENDPGM, 0xdc00_0000]));
    let Err(Error::Decode { offset, field, .. }) = unknown else {
        panic!("{unknown:?}");
    };
    assert_eq!((offset, field), (4, "instruction class"));

    let literal = disassemble(Generation::Gfx7, &support::bytes(&[0x0606_04ff]));
    assert!(matches!(
        literal,
        Err(Error::Decode {
            offset: 4,
            field: "literal constant",
            ..
        })
    ));

    let second = disassemble(Generation::Gfx7, &support::bytes(&[0xf800_08cf]));
    assert!(matches!(
        second,
        Err(Error::Decode {
            offset: 4,
            field: "instruction",
            ..
        })
    ));

    assert_eq!(mnemonic(Class::Mimg, 111), "mimg#111");
}

/// Two encodings no assembler knows, read off the one Gravity Rush 2 compute program that
/// uses them: they are decoded for their length only, so the program reads to its end.
#[test]
fn encodings_outside_the_public_tables_keep_their_length() {
    // v_mov_b32 v19, <operand 249> and the dword that follows it.
    let tagged = one(&[0x7e26_02f9, 0x0004_1515]);
    assert_eq!((tagged.class, tagged.opcode), (Class::Vop, 385));
    assert_eq!(tagged.sources[0], Operand::Tagged(0x0004_1515));
    // Class prefix 110011: two dwords.
    let extended = one(&[0xcc10_5014, 0x0002_0315]);
    assert_eq!(extended.class, Class::Extended);
    assert_eq!(extended.sources[1], Operand::Tagged(0x0002_0315));
    assert_eq!(extended.mnemonic(), "extended#0");
}

const S_ENDPGM: u32 = support::S_ENDPGM;
