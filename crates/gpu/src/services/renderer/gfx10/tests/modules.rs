use std::sync::Arc;

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

use super::Modules;
#[path = "prepare.rs"]
mod prepare;

const S_NOP: u32 = 0xbf80_0000;
/// v_mov_b32 v0, 1.0
const V_MOV_ONE: u32 = 0x7e00_02f2;
const S_ENDPGM: u32 = 0xbf81_0000;
/// exp mrt0, v0, off, off, off done vm
const EXPORT_ONE: [u32; 2] = [0xf800_1801, 0x0000_0000];

/// A pixel program that sets v0 to 1.0, runs `body`, then exports v0, with four user words.
fn pixel(body: &[u32]) -> ShaderBinary {
    let words = [&[V_MOV_ONE], body, &EXPORT_ONE, &[S_ENDPGM]].concat();
    let mut registers = ShaderRegisters::graphics(vec![0; 4], 0x702);
    registers.color_formats = 9;
    registers.preserves_special_floats = Some(true);
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Pixel,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The module a compile of exactly this input makes.
fn compiled(binary: &ShaderBinary) -> Vec<u32> {
    shader::compile(binary).expect("a module").spirv
}

/// A draw's program that doesn't compile is refused with the user words it was given.
#[test]
fn a_compile_refusal_carries_the_user_words() {
    let modules = Modules::default();
    // An instruction word no program has.
    let mut binary = pixel(&[0xffff_ffff]);
    binary.registers.user_sgprs = vec![0xfbd0_3600, 0x68];
    let error = modules.compile(&binary).expect_err("refused").to_string();
    assert!(error.contains("user words [fbd03600, 00000068]"), "{error}");
}

/// The same input twice gives the kept module, which is the one a compile makes.
#[test]
fn the_same_input_is_compiled_once() {
    let modules = Modules::default();
    let binary = pixel(&[S_NOP]);
    let first = modules.compile(&binary).expect("a module");
    let again = modules.compile(&binary.clone()).expect("a module");
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(first.spirv, compiled(&binary));
}

/// A module's words in set 0 are made once, shared by its draws, and are what a relink makes.
#[test]
fn set_zero_is_made_once() {
    let modules = Modules::default();
    let module = modules.compile(&pixel(&[S_NOP])).expect("a module");
    let first = module.in_set_zero().expect("relinked");
    let again = module.in_set_zero().expect("relinked");
    assert_eq!(
        &*first,
        crate::formats::spirv::relink(&module.spirv, 0, &Some).expect("relinked")
    );
    assert!(std::ptr::eq(first.as_ptr(), again.as_ptr()));
}

/// Any difference in the input is another module: one byte of code, one user word, one
/// register field. Each is the module that its own input compiles to.
#[test]
fn every_part_of_the_input_is_in_the_key() {
    let modules = Modules::default();
    let base = pixel(&[S_NOP]);
    let kept = modules.compile(&base).expect("a module");
    let mut code = pixel(&[S_NOP, S_NOP]);
    code.registers = base.registers.clone();
    let mut field = base.clone();
    field.registers.preserves_special_floats = Some(false);
    let mut shorter = base.clone();
    shorter.registers.user_sgprs.pop();
    for other in [code, field, shorter] {
        assert_ne!(other, base);
        let module = modules.compile(&other).expect("a module");
        assert!(!Arc::ptr_eq(&kept, &module), "{other:?}");
        assert_eq!(module.spirv, compiled(&other));
        let again = modules.compile(&other).expect("a module");
        assert!(Arc::ptr_eq(&module, &again));
    }
    let base_again = modules.compile(&base).expect("a module");
    assert!(Arc::ptr_eq(&kept, &base_again));
}

/// A user word the compile never took the value of (a pointer the module reads at run time)
/// is no part of the key: draws that differ in it share the module. One it did read
/// (`UserReads`) is part of it, and a draw with another there gets another module.
#[test]
fn only_the_user_words_a_compile_read_are_in_the_key() {
    let modules = Modules::default();
    let base = pixel(&[S_NOP]);
    let kept = modules.compile(&base).expect("a module");
    let mut pointer = base.clone();
    pointer.registers.user_sgprs[3] = 0x9000_0000;
    let shared = modules.compile(&pointer).expect("a module");
    assert!(Arc::ptr_eq(&kept, &shared), "an unread word");
    assert_eq!(shared.spirv, compiled(&pointer));
    // A variant that read words 1 and 3 is the module only of draws that have them alike.
    let variant = super::variants::Variant {
        user: vec![5, 6, 7, 8],
        read: 1 << 1 | 1 << 3,
        value: kept,
    };
    assert!(variant.is_for(&[0, 6, 0, 8]), "the others are free");
    assert!(!variant.is_for(&[5, 6, 7, 9]), "a read word differs");
    assert!(!variant.is_for(&[5, 6, 7]), "another count of words");
    let reads = shader::UserReads::default();
    reads.note(3, 2);
    assert_eq!(reads.mask(), 1 << 3 | 1 << 4);
}

/// A program that can't be compiled is refused in the same words each time, as a compile
/// would refuse it, and nothing is kept for it.
#[test]
fn a_refusal_keeps_nothing() {
    let modules = Modules::default();
    let mut bad = pixel(&[S_NOP]);
    bad.code.truncate(bad.code.len() - 4);
    let expected = shader::compile(&bad).expect_err("no s_endpgm");
    let words = &bad.registers.user_sgprs;
    let expected = format!(
        "a {:?} program: {expected} (user words {words:08x?})",
        bad.stage
    );
    for _ in 0..2 {
        let error = modules.compile(&bad).expect_err("refused");
        assert_eq!(
            error.to_string(),
            crate::model::Error::Shader(expected.clone()).to_string()
        );
    }
}

/// Past the limit, the longest unused module goes, and is compiled again when it is used.
#[test]
fn the_limit_drops_the_longest_unused() {
    let modules = Modules::new(1);
    let (first, second) = (pixel(&[S_NOP]), pixel(&[S_NOP, S_NOP]));
    let kept = modules.compile(&first).expect("a module");
    modules.compile(&second).expect("a module");
    let again = modules.compile(&first).expect("a module");
    assert!(!Arc::ptr_eq(&kept, &again));
    assert_eq!(again.spirv, kept.spirv);
}
