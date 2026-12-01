//! The primitive prologue of a vertex program. Both known shapes are removed and any other
//! one is refused. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::compare::Program;
use gfx10_support::world::World;
use shader::{
    Error, ExportTarget, Generation, Input, ShaderBinary, ShaderRegisters, ShaderStage, ValueKind,
    compile,
};

/// The toolkit's shape, one instruction per entry.
const TOOLKIT: [&[u32]; 13] = [
    &[0xbfa0_0001],              // s_inst_prefetch 0x1
    &[0x93eb_ff03, 0x0008_0008], // s_bfe_u32 vcc_hi, s3, 0x80008
    &[0x8700_ff03, 0x0000_00ff], // s_and_b32 s0, s3, 0xff
    &[0x8f6a_8c6b],              // s_lshl_b32 vcc_lo, vcc_hi, 12
    &[0x887c_6a00],              // s_or_b32 m0, s0, vcc_lo
    &[0xbf80_0000],              // s_nop 0
    &[0xbf90_0009],              // s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)
    &[0x81ea_6bc0],              // s_sub_i32 vcc_lo, 64, vcc_hi
    &[0x90fe_6ac1],              // s_lshr_b64 exec, -1, vcc_lo
    &[0xf800_0941, 0x0000_0000], // exp prim, v0, off, off, off done
    &[0x81ea_00c0],              // s_sub_i32 vcc_lo, 64, s0
    &[0xbf8c_ff0f],              // s_waitcnt expcnt(0)
    &[0x90fe_6ac1],              // s_lshr_b64 exec, -1, vcc_lo
];

/// The game's shape.
const GAME: [&[u32]; 16] = [
    &[0xbfa0_0003],              // s_inst_prefetch 0x3
    &[0x9380_ff03, 0x0008_0008], // s_bfe_u32 s0, s3, 0x80008
    &[0xbefe_04c1],              // s_mov_b64 exec, -1
    &[0x8f6a_8c00],              // s_lshl_b32 vcc_lo, s0, 12
    &[0xd55d_0005, 0x0415_0010], // v_sad_u32 v5, s16, 0, v5
    &[0xd55d_0008, 0x0421_0011], // v_sad_u32 v8, s17, 0, v8
    &[0x876b_ff03, 0x0000_00ff], // s_and_b32 vcc_hi, s3, 0xff
    &[0x887c_6a6b],              // s_or_b32 m0, vcc_hi, vcc_lo
    &[0xbf80_0000],              // s_nop 0
    &[0xbf90_0009],              // s_sendmsg sendmsg(MSG_GS_ALLOC_REQ)
    &[0x81ea_00c0],              // s_sub_i32 vcc_lo, 64, s0
    &[0x90fe_6ac1],              // s_lshr_b64 exec, -1, vcc_lo
    &[0xf800_0941, 0x0000_0000], // exp prim, v0, off, off, off done
    &[0x81ea_6bc0],              // s_sub_i32 vcc_lo, 64, vcc_hi
    &[0xbf8c_ff0f],              // s_waitcnt expcnt(0)
    &[0x90fe_6ac1],              // s_lshr_b64 exec, -1, vcc_lo
];

/// v0 and v1 are v5 and v8 as floats, exported as a position and, swapped, as parameter 0.
const REST: [u32; 7] = [
    0x7e00_0b05, // v_cvt_f32_i32 v0, v5
    0x7e02_0b08, // v_cvt_f32_i32 v1, v8
    0xf800_08cf, // exp pos0, v0, v1, v0, v1 done
    0x0100_0100,
    0xf800_0203, // exp param0, v1, v0, off, off
    0x0000_0001,
    0xbf81_0000, // s_endpgm
];
/// Ten user words: s16 and s17 are the last two.
const USER_WORDS: usize = 10;

fn vertex(words: &[u32]) -> ShaderBinary {
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Vertex,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::graphics(vec![0; USER_WORDS], 0),
    }
}

/// What the program exports for one vertex of one instance, as whole numbers. The comparison
/// also runs the whole program, prologue included, through the interpreter.
fn exported(prologue: &[&[u32]], vertex_index: u32, instance: u32) -> [f32; 2] {
    let program = Program::new(vertex(&[&prologue.concat(), &REST[..]].concat()));
    let mut world = World::new(0, USER_WORDS);
    (world.vertex, world.instance) = (vertex_index, instance);
    (world.user_data[8], world.user_data[9]) = (100, 2000);
    let agreement = program
        .compare(&world)
        .unwrap_or_else(|text| panic!("{text}"));
    let targets: Vec<ExportTarget> = agreement.exports.iter().map(|export| export.0).collect();
    let expected = [ExportTarget::Position(0), ExportTarget::Parameter(0)];
    assert_eq!(targets, expected);
    let channel = |index| {
        let word: Option<u32> = agreement.exports[0].1[index];
        f32::from_bits(word.expect("an enabled channel"))
    };
    [channel(0), channel(1)]
}

#[test]
fn the_toolkit_shape_leaves_the_indices_alone() {
    assert_eq!(exported(&TOOLKIT, 3, 1), [3.0, 1.0]);
    // Each of the three hints is accepted.
    for hint in [0xbfa0_0002, 0xbfa0_0003] {
        let mut other = TOOLKIT;
        let words = [hint];
        other[0] = &words;
        assert_eq!(exported(&other, 2, 0), [2.0, 0.0]);
    }
}

#[test]
fn the_game_shape_keeps_its_two_additions() {
    // s16 and s17, user words 8 and 9, are added to v5 and v8.
    assert_eq!(exported(&GAME, 3, 1), [103.0, 2001.0]);
    let program = compile(&vertex(&[&GAME.concat(), &REST[..]].concat())).expect("compiles");
    let has = |kind| program.ir.values.iter().any(|value| value.kind == kind);
    for word in [8, 9] {
        assert!(has(ValueKind::UserData(word)), "user word {word}");
    }
    assert!(has(ValueKind::Input(Input::VertexId)));
    assert!(has(ValueKind::Input(Input::InstanceId)));
}

/// The refusal's text. The instruction it names is at `word`.
fn refusal(words: &[u32], word: usize) -> String {
    match compile(&vertex(words)) {
        Err(Error::Decode {
            offset,
            field: "primitive prologue",
            reason,
            ..
        }) => {
            assert_eq!(offset, 4 * word, "{reason}");
            assert!(reason.ends_with(&format!("(word 0x{word:x})")), "{reason}");
            reason
        }
        other => panic!("{other:?}"),
    }
}

/// With any one step replaced, by another one or by nothing, that step's place is named.
#[test]
fn every_step_of_both_shapes_is_required() {
    // v_mov_b32 v0, 1.0 is in neither shape.
    const OTHER: &[u32] = &[0x7e00_02f2];
    for shape in [&TOOLKIT[..], &GAME[..]] {
        for step in 0..shape.len() {
            let word = shape[..step].concat().len();
            for replacement in [OTHER, &[]] {
                let mut changed = shape.to_vec();
                changed[step] = replacement;
                let words = [&changed.concat(), &REST[..]].concat();
                // Only its absence or another opcode at the start is another refusal.
                let reason = refusal(&words, word);
                assert!(reason.contains("known"), "{reason}");
            }
        }
    }
}

/// The same opcodes with one other operand or flag.
#[test]
fn another_operand_or_flag_is_another_prologue() {
    /// A shape, the step to change, its new words, and the instruction that is refused.
    type Change<'a> = (&'a [&'a [u32]], usize, &'a [u32], &'a str);
    let changes: [Change; 7] = [
        // s_inst_prefetch 0x0, which no program starts with.
        (&TOOLKIT, 0, &[0xbfa0_0000], "s_inst_prefetch"),
        // A field of seven bits, not eight, in s_bfe_u32.
        (&TOOLKIT, 1, &[0x93eb_ff03, 0x0007_0008], "s_bfe_u32"),
        // s_and_b32 s1, s3, 0xff
        (&TOOLKIT, 2, &[0x8701_ff03, 0x0000_00ff], "s_and_b32"),
        // exp prim, v1, off, off, off done
        (&TOOLKIT, 9, &[0xf800_0941, 0x0000_0001], "exp"),
        // exp prim, v0, off, off, off, without done
        (&GAME, 12, &[0xf800_0141, 0x0000_0000], "exp"),
        // v_sad_u32 v5, s15, 0, v5
        (&GAME, 4, &[0xd55d_0005, 0x0415_000f], "v_sad_u32"),
        // s_waitcnt with the counts of a vector read too.
        (&GAME, 14, &[0xbf8c_6122], "s_waitcnt"),
    ];
    for (shape, step, words, name) in changes {
        let mut changed = shape.to_vec();
        changed[step] = words;
        let word = shape[..step].concat().len();
        let text = refusal(&[&changed.concat(), &REST[..]].concat(), word);
        assert!(text.starts_with(name), "{text}");
    }
    // A program that ends inside its prologue is refused too, at its first instruction.
    let words = [&TOOLKIT[..4].concat()[..], &[0xbf81_0000]].concat();
    refusal(&words, 6);
}

/// What the prologue leaves in its registers is not defined for the rest of the program.
#[test]
fn the_wave_counts_cannot_be_read_after_the_prologue() {
    // v_mov_b32 v0, vcc_hi; v_mov_b32 v0, s0
    for (read, name) in [(0x7e00_026b, "VccHi"), (0x7e00_0200, "Sgpr(0)")] {
        let words = [&TOOLKIT.concat()[..], &[read], &REST].concat();
        let error = compile(&vertex(&words)).expect_err("undefined");
        assert!(error.to_string().contains(name), "{error}");
    }
}
