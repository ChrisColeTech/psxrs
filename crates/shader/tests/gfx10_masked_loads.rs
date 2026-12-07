//! Loads of a stored image that no store can meet, by a mask image
//! (`model/masked_loads.rs`, GTA VI's `8bf45af5`): each thread loads its right neighbour of
//! the image it stores to and the mask's bit of that neighbour, keeps the texel where the bit
//! is set, and stores to its own texel only where its own bit is clear. So a texel is stored
//! to only where it is never kept, and the loads need no place. Without the guard on the
//! store, or without the select on the bit, the dispatch is refused for the race.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchSize, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v4 = v0 (x); v5 = v1 (y); v6 = x + 1; v7 = y.
const COORDINATES: [u32; 4] = [0x7e08_0300, 0x7e0a_0301, 0x4a0c_0881, 0x7e0e_0305];
/// image_load v[8:11], v[6:7], s[8:15] (the image); image_load v12, v[6:7], s[0:7] (the
/// mask); v12 &= s16; v_cmp_ne_u32 vcc, 0, v12.
const NEIGHBOUR: [u32; 9] = [
    0xf000_0f08,
    0x0002_0806,
    0xf000_0108,
    0x0000_0c06,
    0xbf8c_3f70,
    0x3618_1810,
    0x7d8a_1880,
    0xbf8c_3f70,
    0xbf8c_3f70,
];
/// v8..v11 = vcc ? v8..v11 : 0.
const KEEP: [u32; 4] = [0x0210_1080, 0x0212_1280, 0x0214_1480, 0x0216_1680];
/// image_load v13, v[4:5], s[0:7]; v13 &= s16; v_cmp_eq_u32 vcc, 0, v13.
const OWN: [u32; 6] = [
    0xf000_0108,
    0x0000_0d04,
    0xbf8c_3f70,
    0x361a_1a10,
    0x7d84_1a80,
    0xbf8c_3f70,
];
/// s_and_saveexec_b64 s[20:21], vcc
const GUARD: u32 = 0xbe94_246a;
/// image_store v[8:11], v[4:5], s[8:15]
const STORE: [u32; 2] = [0xf020_0f08, 0x0002_0804];
/// 20 user words: the mask's T# (s0 to s7), the image's (s8 to s15), the word s16.
const RESOURCES: u32 = 0x13a8;
const TYPE_2D: u32 = 0x9 << 28;

fn binary(words: &[u32]) -> (ShaderBinary, Vec<u32>) {
    let mut user_data = vec![0; 20];
    user_data[3] = TYPE_2D;
    user_data[11] = TYPE_2D;
    user_data[16] = 1;
    let mut registers = ShaderRegisters::compute(user_data.clone());
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    let code = words.iter().chain(&[S_ENDPGM]);
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: code.flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    (binary, user_data)
}

fn checked(guarded: bool, kept: bool) -> Result<(), String> {
    let mut words = [&COORDINATES[..], &NEIGHBOUR].concat();
    if kept {
        words.extend(KEEP);
    }
    words.extend(OWN);
    if guarded {
        words.push(GUARD);
    }
    words.extend(STORE);
    let (binary, user_data) = binary(&words);
    let module = compile_dispatch(&binary).expect("compiles");
    let size = DispatchSize::Groups([1, 1, 1]);
    let checked = support::dispatch::run(&module, size, &user_data, |inputs| inputs.spirv.to_vec());
    match checked {
        Ok(spirv) => {
            assert!(support::spirv_val(&spirv), "spirv-val is installed");
            Ok(())
        }
        Err(error) => Err(error.to_string()),
    }
}

#[test]
fn a_neighbour_kept_where_its_mask_bit_is_set_and_stored_where_its_own_is_clear_passes() {
    checked(true, true).expect("checked");
}

#[test]
fn a_store_that_isn_t_guarded_by_the_mask_is_refused_for_the_race() {
    let error = checked(false, true).expect_err("refused");
    assert!(error.contains("loads"), "{error}");
}

#[test]
fn a_neighbour_used_whatever_its_mask_bit_is_refused_for_the_race() {
    let error = checked(true, false).expect_err("refused");
    assert!(error.contains("loads"), "{error}");
}
