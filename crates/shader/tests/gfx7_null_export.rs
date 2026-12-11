//! gfx7's `exp null` (`translate/export.rs`): an export to the ISA's null target writes no
//! render target and carries only its flags, where the translator used to refuse target 9.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{ExportTarget, Operation, ShaderStage, compile};
use support::{S_ENDPGM, binary, vop1};

const V_MOV_B32: u32 = 385;
/// `exp null v0, off, off, off done vm`: enabled channel x, valid mask, target 9.
const NULL_X: [u32; 2] = [0xf800_1891, 0];
/// `exp mrt0 v0, v0, v0, v0 done vm`: the same channels, to render target 0.
const MRT0: [u32; 2] = [0xf800_180f, 0];

fn exports(words: &[u32]) -> Vec<ExportTarget> {
    let compiled = compile(&binary(ShaderStage::Pixel, words)).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let block = compiled.ir.block.iter();
    block
        .filter_map(|effect| match effect {
            Operation::Export { target, .. } => Some(*target),
            _ => None,
        })
        .collect()
}

fn program(export: [u32; 2]) -> Vec<u32> {
    let mut words = vec![vop1(V_MOV_B32, 0, support::LITERAL), 1.0_f32.to_bits()];
    words.extend_from_slice(&export);
    words.push(S_ENDPGM);
    words
}

#[test]
fn a_null_export_writes_no_target() {
    assert!(exports(&program(NULL_X)).is_empty());
}

#[test]
fn a_render_target_export_still_writes_its_target() {
    assert_eq!(exports(&program(MRT0)), [ExportTarget::RenderTarget(0)]);
}
