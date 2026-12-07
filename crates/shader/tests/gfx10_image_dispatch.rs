//! gfx10 image forms in dispatches: stores of other shapes, channels and widths, stores at a
//! mip level, sizes, and samples, each through the dispatch's check and `spirv-val`.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchSize, Generation, Operation, ShaderBinary, ShaderRegisters, ShaderStage,
    UnaryOp, ValueKind, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_mov_b32 v4, v0; v5, v1; v6, v2; v3, v0: the coordinates and a fourth channel.
const MOVES: [u32; 4] = [0x7e08_0300, 0x7e0a_0301, 0x7e0c_0302, 0x7e06_0300];
/// v_mov_b32 v7, s8: the level.
const LEVEL: u32 = 0x7e0e_0208;
/// image_store_mip v[0:3], v[4:7], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D_ARRAY glc
const STORE_MIP_ARRAY: [u32; 2] = [0xf024_2f28, 0x0000_0004];
/// image_store v[0:1], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D d16
const STORE_HALVES: [u32; 2] = [0xf020_0f08, 0x8000_0004];
/// image_store v0, v4, s[0:7] dmask:0x1 dim:SQ_RSRC_IMG_1D
const STORE_LINE: [u32; 2] = [0xf020_0100, 0x0000_0004];
/// image_get_resinfo v[8:11], v6, s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
const SIZE: [u32; 2] = [0xf038_0f08, 0x0000_0806];
/// image_load_mip v[8:11], v[4:6], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
const LOAD_MIP: [u32; 2] = [0xf004_0f08, 0x0000_0804];
/// v_cvt_f32_u32 v12, v4; v13, v5; image_sample_lz v[8:11], v[12:13], s[0:7], s[16:19] 2D
const SAMPLE: [u32; 4] = [0x7e18_0d04, 0x7e1a_0d05, 0xf09c_0f08, 0x0080_080c];
/// image_store v[8:11], v[4:5], s[8:15] dmask:0xf dim:SQ_RSRC_IMG_2D
const STORE_SECOND: [u32; 2] = [0xf020_0f08, 0x0002_0804];
/// RSRC2 with 8, 12, 16 and 20 user words, the group numbers and the thread numbers.
const RESOURCES: [(usize, u32); 4] = [(8, 0x1390), (12, 0x1398), (16, 0x13a0), (20, 0x13a8)];
/// T# types (word 3, bits 28 to 31).
const TYPE_1D: u32 = 0x8 << 28;
const TYPE_2D: u32 = 0x9 << 28;
const TYPE_3D: u32 = 0xa << 28;
const TYPE_2D_ARRAY: u32 = 0xd << 28;

fn binary(words: &[u32], user_data: Vec<u32>) -> ShaderBinary {
    let resources = RESOURCES
        .iter()
        .find(|(count, _)| *count == user_data.len())
        .expect("a user word count")
        .1;
    let words = words.iter().chain(&[S_ENDPGM]);
    let mut registers = ShaderRegisters::compute(user_data);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, resources).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

fn t_sharp(kind: u32) -> [u32; 8] {
    [0, 0, 0, kind, 0, 0, 0, 0]
}

fn valid(spirv: &[u32]) {
    assert!(support::spirv_val(spirv), "spirv-val is installed");
}

/// The dispatch of one group, checked; its words, or the check's refusal.
fn checked(words: &[u32], user_data: &[u32]) -> Result<Vec<u32>, shader::Error> {
    let module = compile_dispatch(&binary(words, user_data.to_vec())).expect("compiles");
    let size = DispatchSize::Groups([1, 1, 1]);
    support::dispatch::run(&module, size, user_data, |inputs| inputs.spirv.to_vec())
}

#[test]
fn a_store_at_a_mip_level_passes_and_the_device_is_told_the_level() {
    let words = [&MOVES[..], &[LEVEL], &STORE_MIP_ARRAY].concat();
    for level in [0, 1, 3] {
        let user_data = [&t_sharp(TYPE_2D_ARRAY)[..], &[level, 0, 0, 0]].concat();
        valid(&checked(&words, &user_data).expect("checked"));
        let module = compile_dispatch(&binary(&words, user_data.to_vec())).expect("compiles");
        let levels = module
            .image_levels(&user_data, &mut |_| None)
            .expect("levels");
        assert_eq!(levels, [(0, level)]);
    }
}

/// Which T# types a texel store takes, by the instruction's dimension: its own type, and a
/// plain 2D one for the array form (`translate/gfx10/image.rs` `array_over_plane`). Other
/// pairs are refused by the types, as before.
#[test]
fn a_2d_array_store_takes_a_2d_t_sharp_and_the_other_pairs_are_refused() {
    let array = [&MOVES[..], &[LEVEL], &STORE_MIP_ARRAY].concat();
    let plane = [&MOVES[..], &STORE_HALVES].concat();
    let line = [&MOVES[..], &STORE_LINE].concat();
    let user = |kind| [&t_sharp(kind)[..], &[0, 0, 0, 0]].concat();
    for (name, words, kind, passes) in [
        ("2D array over 2D", &array, TYPE_2D, true),
        ("2D array over 2D array", &array, TYPE_2D_ARRAY, true),
        ("2D array over 3D", &array, TYPE_3D, false),
        ("2D array over 1D", &array, TYPE_1D, false),
        ("2D over 2D array", &plane, TYPE_2D_ARRAY, false),
        ("2D over 3D", &plane, TYPE_3D, false),
        ("1D over 2D", &line, TYPE_2D, false),
    ] {
        let user_data = user(kind);
        let compiled = compile_dispatch(&binary(words, user_data.clone()));
        match (compiled, passes) {
            (Ok(_), true) => valid(&checked(words, &user_data).expect("checked")),
            (Err(error), false) => {
                let text = error.to_string();
                assert!(text.contains("the T# at"), "{name}: {text}");
            }
            (other, _) => panic!("{name}: {:?}", other.err()),
        }
    }
}

#[test]
fn a_level_that_isn_t_one_number_is_refused() {
    // v_mov_b32 v7, v0: the thread's own number is the level.
    let words = [&MOVES[..], &[0x7e0e_0300], &STORE_MIP_ARRAY].concat();
    let user_data = [&t_sharp(TYPE_2D_ARRAY)[..], &[0, 0, 0, 0]].concat();
    let error = checked(&words, &user_data)
        .expect_err("refused")
        .to_string();
    assert!(
        error.contains("isn't one number for the dispatch"),
        "{error}"
    );
}

#[test]
fn a_d16_store_reads_each_channel_from_a_half_register() {
    let user_data = t_sharp(TYPE_2D);
    let words = [&MOVES[..], &STORE_HALVES].concat();
    let module = compile_dispatch(&binary(&words, user_data.to_vec())).expect("compiles");
    let program = module.program();
    let Some(Operation::StoreTexel { values, .. }) = program.block.first() else {
        panic!("{:?}", program.block);
    };
    for value in values {
        let kind = &program.value(*value).expect("a value").kind;
        let half = matches!(
            kind,
            ValueKind::Unary {
                op: UnaryOp::HalfToFloat,
                ..
            }
        );
        assert!(half, "{kind:?}");
    }
    valid(&checked(&words, &user_data).expect("checked"));
}

/// Each thread stores texel (2x, 2y) of its place (x, y) in a dispatch of 2 x 2 groups: a
/// step of two texels, two threads never meet. With x = 2 thread + 8 group, thread 4 of group 0
/// and thread 0 of group 1 meet. The first failed before ("isn't one axis").
#[test]
fn a_store_every_other_texel_passes_and_one_whose_groups_overlap_is_refused() {
    // v_lshl_add_u32 v4, s8, 3, v0; v5, s9, 3, v1; v_lshlrev_b32 v4, 1, v4; v5, 1, v5
    let doubled = [0xd746_0004, 0x0401_0608, 0xd746_0005, 0x0405_0609];
    let doubled = [&doubled[..], &[0x3408_0881, 0x340a_0a81]].concat();
    // v_lshlrev_b32 v4, 1, v0; v_lshl_add_u32 v4, s8, 3, v4
    let overlapping = [0x3408_0081, 0xd746_0004, 0x0411_0608];
    // image_store v[0:3], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
    let store = [0xf020_0f08, 0x0000_0004];
    let user_data = t_sharp(TYPE_2D);
    let size = DispatchSize::Groups([2, 2, 1]);
    let run = |places: &[u32]| {
        let words = [&MOVES[..], places, &store].concat();
        let module = compile_dispatch(&binary(&words, user_data.to_vec())).expect("compiles");
        support::dispatch::run(&module, size, &user_data, |it| it.spirv.to_vec())
    };
    valid(&run(&doubled).expect("checked"));
    let error = run(&overlapping).expect_err("groups overlap");
    assert!(error.to_string().contains("isn't one axis"), "{error}");
}

#[test]
fn a_1d_store_that_two_threads_share_is_refused_by_axis() {
    // Groups of 8 x 8: the store follows x, so the threads along y share each texel.
    let user_data = t_sharp(TYPE_1D);
    let words = [&MOVES[..], &STORE_LINE].concat();
    let error = checked(&words, &user_data).expect_err("y is not followed");
    assert!(error.to_string().contains("axis 1"), "{error}");
}

#[test]
fn sizes_loads_at_a_level_and_samples_compile_in_a_dispatch() {
    let stored = t_sharp(TYPE_2D);
    for (read, words) in [
        ("size", &SIZE[..]),
        ("load_mip", &LOAD_MIP[..]),
        ("sample", &SAMPLE[..]),
    ] {
        let mut user_data = [&t_sharp(TYPE_2D)[..], &stored[..]].concat();
        if read == "sample" {
            user_data.extend([0; 4]);
        }
        let words = [&MOVES[..], words, &STORE_SECOND].concat();
        valid(&checked(&words, &user_data).unwrap_or_else(|error| panic!("{read}: {error}")));
    }
}
