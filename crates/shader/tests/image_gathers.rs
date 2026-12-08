//! gfx7 `image_gather4_lz`: one channel of the four texels a bilinear filter reads, as gfx10's
//! rule (Second Son's pixel program `b27f3103`). Encodings are `llvm-mc -mcpu=bonaire`
//! output; every module goes through `spirv-val`.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::binary::Disassemble;
use shader::{SampleOp, ShaderStage, ValueKind, compile};
use support::{LITERAL, S_ENDPGM, vop1};

const V_MOV_B32: u32 = 385;
/// `image_gather4_lz v[4:7], v[0:1], s[0:7], s[8:11] dmask:0x2`.
const GATHER_GREEN: [u32; 2] = [0xf11c_0200, 0x0040_0400];
/// The same with `dmask:0x3`: two channels, which a gather can't give.
const GATHER_TWO: [u32; 2] = [0xf11c_0300, 0x0040_0400];
/// `exp mrt0 v4, v5, v6, v7 done vm`.
const EXPORT_GATHERED: [u32; 2] = [0xf800_180f, 0x0706_0504];

fn words(gather: [u32; 2]) -> Vec<u32> {
    let mut words = Vec::new();
    for register in 0..=1u32 {
        let value = 0.25 * (register + 1) as f32;
        words.extend_from_slice(&[vop1(V_MOV_B32, register, LITERAL), value.to_bits()]);
    }
    words.extend_from_slice(&gather);
    words.extend_from_slice(&EXPORT_GATHERED);
    words.push(S_ENDPGM);
    words
}

#[test]
fn a_gather_of_one_channel_from_level_zero_is_an_image_gather() {
    let binary = support::binary(ShaderStage::Pixel, &words(GATHER_GREEN));
    let compiled = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let gathers = compiled.ir.values.iter().filter(|value| {
        matches!(
            value.kind,
            ValueKind::Sample {
                op: SampleOp::Gather(1),
                ..
            }
        )
    });
    assert_eq!(gathers.count(), 1, "one gather of green");
    let mut module = rspirv::dr::Loader::new();
    rspirv::binary::parse_words(&compiled.spirv, &mut module).expect("parses");
    let text = module.module().disassemble();
    assert!(text.contains("OpImageGather"), "no gather in\n{text}");
}

#[test]
fn a_gather_of_two_channels_is_refused_by_name() {
    let binary = support::binary(ShaderStage::Pixel, &words(GATHER_TWO));
    let error = compile(&binary).expect_err("refused").to_string();
    assert!(
        error.contains("a gather of channels 0x3 has no rule"),
        "{error}"
    );
}
