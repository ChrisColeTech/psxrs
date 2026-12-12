#![allow(clippy::expect_used)]

//! What a kept module depends on. The encodings are the device tests' (`texture_scene`).

use shader::{FetchAttribute, FetchShader, WordPath};

use super::{Key, Modules};
use crate::services::kept::Shared;

/// The position inputs x and y, and the perspective weights.
const POSITION: u32 = 0x300;
pub const WEIGHTS: u32 = 2;

/// Interpolates coordinates and samples the T# in `s[0:7]` with the S# in `s[8:11]`.
pub const SAMPLE: [u32; 10] = [
    0xbefc_030c, // s_mov_b32 m0, s12
    0xc808_0000, // v_interp_p1_f32 v2, v0, attr0.x
    0xc809_0001, // v_interp_p2_f32 v2, v1, attr0.x
    0xc80c_0100, // v_interp_p1_f32 v3, v0, attr0.y
    0xc80d_0101, // v_interp_p2_f32 v3, v1, attr0.y
    0x7e08_0280, // v_mov_b32 v4, 0
    0x7e0a_0280, // v_mov_b32 v5, 0
    0xf090_0f00, // image_sample_l v[0:3], v[2:5], s[0:7], s[8:11] dmask:0xf
    0x0040_0002,
    0xbf81_0000, // s_endpgm
];

pub fn with_export(code: &[u32]) -> Vec<u32> {
    let (end, before) = code.split_last().expect("code");
    // exp mrt0 v0, v1, v2, v3 done vm
    [before, &[0xf800_180f, 0x0302_0100, *end]].concat()
}

/// As `SAMPLE`, with the T# behind the pointer in `s[0:1]` and the S# in `s[4:7]`.
pub fn sample_table() -> Vec<u32> {
    let mut code = SAMPLE.to_vec();
    code[0] = 0xbefc_0308; // s_mov_b32 m0, s8
    code[8] = 0x0023_0002; // ... s[12:19], s[4:7]
    code.insert(1, 0xc0c6_0100); // s_load_dwordx8 s[12:19], s[0:1], 0
    with_export(&code)
}

pub fn bytes(words: &[u32]) -> Shared<u8> {
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    bytes.into()
}

type Made = Result<Vec<u32>, String>;

fn made(modules: &mut Modules, key: &Key) -> Made {
    let module = modules.module(key, 0);
    module
        .map(|it| it.spirv.to_vec())
        .map_err(|e| e.to_string())
}

/// Every key gives its own module (or refusal) from one cache, again when it is asked for
/// again, and the same one as an empty cache gives.
fn all_differ(what: &str, keys: &[Key]) {
    let mut modules = Modules::new(true);
    let first: Vec<Made> = keys.iter().map(|key| made(&mut modules, key)).collect();
    assert!(first[0].is_ok(), "{what}: {:?}", first[0]);
    for (index, (key, found)) in keys.iter().zip(&first).enumerate() {
        let same = first[..index].iter().position(|other| other == found);
        assert_eq!(same, None, "{what}: input {index} changes nothing");
        assert!(made(&mut modules, key) == *found, "{what}: {index} again");
        let alone = made(&mut Modules::new(true), key);
        assert!(alone == *found, "{what}: {index} alone");
    }
}

pub fn pixel(code: &[u32], enable: u32, user: &[u32]) -> Key {
    Key::new((false, &bytes(code)), (enable, (true, false)), user, None)
}

/// A vertex program's float operations carry `NoContraction` unless the device rounds each
/// one alone (F1.md), so the two compile to different modules.
#[test]
fn the_devices_rounding_changes_a_vertex_module() {
    // v_cvt_f32_u32 v4, v0; v_mul_f32 v4, v4, v4; exp pos0 v4, v4, v4, v4 done; s_endpgm
    let code = bytes(&[
        0x7e08_0d00,
        0x1008_0904,
        0xf800_08cf,
        0x0404_0404,
        0xbf81_0000,
    ]);
    let key = |rounds| Key::new((true, &code), (0, (true, rounds)), &[], None);
    all_differ("rounding", &[key(false), key(true)]);
}

/// A T# of this type and a zero S#.
fn texture(kind: u32) -> Vec<u32> {
    let mut words = vec![0; 12];
    words[3] = kind << 28;
    words
}

#[test]
fn each_input_changes_the_module() {
    // exp mrt0 v0, v1, v1, v1 done vm, after an optional v_mov_b32 v0, 0 or 1.0
    let export = [0xf800_180f, 0x0101_0100, 0xbf81_0000];
    let after = |first: u32| [&[first], &export[..]].concat();
    let codes = [export.to_vec(), after(0x7e00_0280), after(0x7e00_02f2)];
    let keys = codes.map(|code| pixel(&code, POSITION, &[]));
    all_differ("code", &keys);
    let y_and_z = 0x600;
    all_differ("enable", &[keys[0].clone(), pixel(&export, y_and_z, &[])]);

    let mut other = keys[0].clone();
    other.preserves_special_floats = false;
    all_differ("special floats", &[keys[0].clone(), other]);
    let end = pixel(&[0xbf81_0000], 0, &[]);
    let mut vertex = end.clone();
    vertex.vertex = true;
    all_differ("stage", &[end, vertex]);

    // v_mov_b32 v0, s1: user data, unless there are fewer words than two.
    let reads = after(0x7e00_0201);
    let counts = [2, 1].map(|count| pixel(&reads, POSITION, &vec![0; count]));
    all_differ("user data's length", &counts);
    let sample = with_export(&SAMPLE);
    let drawn = |kind| pixel(&sample, WEIGHTS, &texture(kind)).with_tables(Vec::new());
    let assumed = pixel(&sample, WEIGHTS, &texture(10));
    all_differ("a T# in user data", &[drawn(9), drawn(10), drawn(14)]);
    all_differ("assumed images", &[assumed, drawn(10)]);

    let behind = sample_table();
    let table = |kind: u32| {
        let words = texture(kind)[..8].to_vec();
        let tables = vec![(WordPath::user_data(0).behind(0), words)];
        pixel(&behind, WEIGHTS, &[0; 8]).with_tables(tables)
    };
    let mut keys = vec![table(9), table(10), table(14)];
    keys.push(pixel(&behind, WEIGHTS, &[0; 8]).with_tables(Vec::new()));
    all_differ("a T# in a table", &keys);
}

/// A vertex program's attributes: the module depends on where each goes and how many there
/// are. Every field is in the key and comes back from it, the ones the draw reads included.
#[test]
fn each_fetch_field_is_in_the_key() {
    let attribute = |[register, components, table_register, index_register]: [u8; 4],
                     table_dword: u32,
                     offset: u16| FetchAttribute {
        register,
        components,
        table_register,
        table_dword,
        index_register,
        offset,
    };
    // s_swappc_b64 s[0:1], s[0:1]; exp pos0 v4, v5, v6, v7 done; s_endpgm
    let code = bytes(&[0xbe80_2100, 0xf800_08cf, 0x0706_0504, 0xbf81_0000]);
    let key = |attributes: &[FetchAttribute]| {
        let fetch = FetchShader {
            attributes: attributes.to_vec(),
            ..FetchShader::default()
        };
        let key = Key::new((true, &code), (0, (true, false)), &[0; 4], Some(&fetch));
        assert_eq!(key.binary().registers.fetch, attributes);
        key
    };
    let changed = [
        attribute([5, 4, 2, 0], 0, 0),
        attribute([4, 3, 2, 0], 0, 0),
        attribute([4, 4, 4, 0], 0, 0),
        attribute([4, 4, 2, 3], 0, 0),
        attribute([4, 4, 2, 0], 4, 0),
        attribute([4, 4, 2, 0], 0, 4),
    ];
    let first = key(&[attribute([4, 4, 2, 0], 0, 0)]);
    for attribute in changed {
        assert!(key(&[attribute]) != first, "{attribute:?}");
    }
    let parts = [attribute([4, 2, 2, 0], 0, 0), attribute([6, 4, 2, 0], 0, 0)];
    all_differ("attributes", &[first, key(&changed[..1]), key(&parts)]);
}

/// FLWIN-DRAW D5: equal SPIR-V of two modules is one `Shared`, so a link key holding it is
/// found by its pointer; SPIR-V that differs in a word is its own.
#[test]
fn equal_spirv_is_one_shared() {
    let mut spirvs = Default::default();
    let first: Shared<u32> = vec![0x0723_0203, 1, 2, 3].into();
    let held = super::one_spirv(&mut spirvs, first.clone());
    let again = super::one_spirv(&mut spirvs, vec![0x0723_0203, 1, 2, 3].into());
    assert!(std::ptr::eq(&held[..], &first[..]) && std::ptr::eq(&again[..], &first[..]));
    let other = super::one_spirv(&mut spirvs, vec![0x0723_0203, 1, 2, 4].into());
    assert!(!std::ptr::eq(&other[..], &first[..]));
    assert_eq!(*other, [0x0723_0203, 1, 2, 4]);
}
