//! Images of integer texels in a dispatch (`ShaderRegisters::texel_numbers`): a fetch from one
//! and a store to another are declared with unsigned or signed texels, take and give the
//! registers' words, and pass `spirv-val`; a sample of integer texels is refused by name.
//! `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchModule, Generation, ShaderBinary, ShaderRegisters, ShaderStage,
    TexelNumber, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_mov_b32 v4, v0; v5, v1; v6, v2: the coordinates and the level.
const MOVES: [u32; 3] = [0x7e08_0300, 0x7e0a_0301, 0x7e0c_0302];
/// image_load_mip v[8:11], v[4:6], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D
const LOAD_MIP: [u32; 2] = [0xf004_0f08, 0x0000_0804];
/// v_cvt_f32_u32 v12, v4; v13, v5; image_sample_lz v[8:11], v[12:13], s[0:7], s[16:19] 2D
const SAMPLE: [u32; 4] = [0x7e18_0d04, 0x7e1a_0d05, 0xf09c_0f08, 0x0080_080c];
/// image_store v[8:11], v[4:5], s[8:15] dmask:0xf dim:SQ_RSRC_IMG_2D
const STORE_SECOND: [u32; 2] = [0xf020_0f08, 0x0002_0804];
/// RSRC2 with 16 and 20 user words, the group numbers and the thread numbers.
const RESOURCES: [(usize, u32); 2] = [(16, 0x13a0), (20, 0x13a8)];
const TYPE_2D: u32 = 0x9 << 28;

fn compile(words: &[u32], numbers: Option<TexelNumber>) -> Result<DispatchModule, shader::Error> {
    let mut user_data = [[0, 0, 0, TYPE_2D, 0, 0, 0, 0]; 2].concat();
    if words.windows(SAMPLE.len()).any(|it| it == SAMPLE) {
        user_data.extend([0; 4]);
    }
    let resources = RESOURCES.iter().find(|it| it.0 == user_data.len());
    let resources = resources.expect("a user word count").1;
    let mut registers = ShaderRegisters::compute(user_data);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, resources).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    let words = [&MOVES[..], words, &[S_ENDPGM]].concat();
    let mut binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    let module = compile_dispatch(&binary)?;
    let Some(number) = numbers else {
        return Ok(module);
    };
    // Every image binding holds `number`s.
    let images = module
        .resources()
        .images
        .iter()
        .map(|it| (it.binding, number));
    binary.registers.texel_numbers = images.collect();
    compile_dispatch(&binary)
}

#[test]
fn a_fetch_and_a_store_of_integer_texels_pass_spirv_val() {
    let words = [&LOAD_MIP[..], &STORE_SECOND].concat();
    for number in [TexelNumber::Unsigned, TexelNumber::Signed] {
        let module = compile(&words, Some(number)).expect("compiles");
        assert_eq!(module.texel_numbers().len(), 2, "{number:?}");
        let valid = support::spirv_val(module.words_to_validate());
        assert!(valid, "{number:?}: spirv-val is installed and passes");
    }
}

#[test]
fn integer_texels_change_the_module_and_floats_are_the_default() {
    let words = [&LOAD_MIP[..], &STORE_SECOND].concat();
    let floats = compile(&words, None).expect("compiles");
    let integers = compile(&words, Some(TexelNumber::Unsigned)).expect("compiles");
    assert!(floats.texel_numbers().is_empty());
    assert_ne!(floats.words_to_validate(), integers.words_to_validate());
}

#[test]
fn a_sample_of_integer_texels_is_refused() {
    let words = [&SAMPLE[..], &STORE_SECOND].concat();
    let error = compile(&words, Some(TexelNumber::Unsigned)).expect_err("refused");
    assert!(
        error.to_string().contains("of integers, and sampled"),
        "{error}"
    );
}
