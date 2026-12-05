//! `image_store` in a dispatch, and the dispatch's texel fetch: both answer as the console does
//! for a texel outside the image (the store is skipped, the fetch gives 0). `llvm-mc
//! -mcpu=gfx1013` assembled the words. GTA VI's first dispatch (`373d02fd`) stores a 3D
//! volume this way, from thread numbers that run past the volume's size.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, Generation, Operation, ShaderBinary, ShaderRegisters, ShaderStage,
    compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_mov_b32 v4, v0; v5, v1; v6, v2; v3, v0: the coordinates and a fourth channel.
const MOVES: [u32; 4] = [0x7e08_0300, 0x7e0a_0301, 0x7e0c_0302, 0x7e06_0300];
/// image_store v[0:3], v[4:6], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_3D
const STORE_3D: [u32; 2] = [0xf020_0f10, 0x0000_0004];
/// The same with dmask 0x7 (data v[0:2]).
const STORE_3D_XYZ: [u32; 2] = [0xf020_0710, 0x0000_0004];
/// image_load v[0:3], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D, then a dword store of v0:
/// v_lshlrev_b32 v1, 2, v4; buffer_store_dword v0, v1, s[8:11], 0 offen
const LOAD_2D: [u32; 5] = [
    0xf000_0f08,
    0x0000_0004,
    0x3402_0882,
    0xe070_1000,
    0x8002_0001,
];
/// Eight (or twelve) user words, the three group numbers and three thread numbers.
const RESOURCES_8: u32 = 0x1390;
const RESOURCES_12: u32 = 0x1398;
/// A T#'s type field (word 3, bits 28 to 31).
const TYPE_2D: u32 = 0x9 << 28;
const TYPE_3D: u32 = 0xa << 28;

fn binary(words: &[u32], user_data: Vec<u32>, resources: u32) -> ShaderBinary {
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

fn valid(spirv: &[u32]) {
    if let Some(Err(message)) = support::validate(spirv) {
        panic!("{message}");
    }
}

fn t_sharp(kind: u32) -> Vec<u32> {
    vec![0, 0, 0, kind, 0, 0, 0, 0]
}

#[test]
fn a_3d_store_of_four_channels_compiles_to_a_guarded_image_write() {
    let user_data = t_sharp(TYPE_3D);
    let binary = binary(
        &[&MOVES[..], &STORE_3D].concat(),
        user_data.clone(),
        RESOURCES_8,
    );
    let module = compile_dispatch(&binary).expect("compiles");
    let stores: Vec<_> = (module.program().block.iter())
        .filter_map(|effect| match effect {
            Operation::StoreTexel { coordinates, .. } => Some(coordinates.len()),
            _ => None,
        })
        .collect();
    assert_eq!(stores, [3], "one store with three coordinates");
    // The dispatch's check doesn't take a texel store yet (docs/waves/GTA6.md, picture track).
    let size = shader::DispatchSize::Groups([1; 3]);
    let checked = support::dispatch::run(&module, size, &user_data, |_| ());
    let error = checked.expect_err("no check for a texel store yet");
    assert!(error.to_string().contains("an image store"), "{error}");
}

#[test]
fn a_store_of_some_channels_is_refused_by_name() {
    let words = [&MOVES[..], &STORE_3D_XYZ].concat();
    let error = compile_dispatch(&binary(&words, t_sharp(TYPE_3D), RESOURCES_8))
        .expect_err("a partial store");
    assert!(
        error.to_string().contains("a store of channels 0x7"),
        "{error}"
    );
}

#[test]
fn a_dispatchs_texel_fetch_compiles_with_its_range_check() {
    let mut user_data = t_sharp(TYPE_2D);
    user_data.extend([0, 0, 64, 0]);
    let mut binary = binary(
        &[&MOVES[..], &LOAD_2D].concat(),
        user_data.clone(),
        RESOURCES_12,
    );
    // One row of threads, so each stores its own dword (at 4 times its x).
    binary.registers.workgroup_size = [64, 1, 1];
    let module = compile_dispatch(&binary).expect("compiles");
    valid(&support::dispatch::spirv(&module, &user_data));
}
