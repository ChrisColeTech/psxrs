//! gfx7 untyped `buffer_load_format_*`: the format comes from the V#, which the draw reads
//! (`UntypedFormat`). Without one the load is refused by name; a planning compile tells the
//! draw where the V# is; each format and component select then compiles as the V# says.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    Generation, Operation, ShaderBinary, ShaderRegisters, ShaderStage, UntypedFormat, ValueKind,
    WordPath, compile,
};
use support::{S_ENDPGM, bytes, export_x};

/// `buffer_load_format_xyzw v[4:7], v0, s[8:11], 0 idxen` (`llvm-mc -mcpu=bonaire`).
const LOAD: [u32; 2] = [0xe00c_2000, 0x8002_0400];

/// Word 3 of a V#: the selects (x, y, z, w), the number format and the data format.
fn word3(selects: [u32; 4], number: u32, data: u32) -> u32 {
    let [x, y, z, w] = selects;
    x | y << 3 | z << 6 | w << 9 | number << 12 | data << 15
}

/// A vertex program that loads and exports channel x, with `formats` from its draw.
fn program(formats: &[u32], planning: bool) -> ShaderBinary {
    let mut words = LOAD.to_vec();
    words.extend_from_slice(&export_x(4));
    words.push(S_ENDPGM);
    let mut registers = ShaderRegisters::graphics(vec![0; 16], support::PERSPECTIVE_CENTER);
    registers.untyped_planning = planning;
    let formats = formats.iter().map(|word| UntypedFormat::of_gfx7(*word));
    registers.untyped_formats = formats.collect::<Result<_, _>>().expect("formats");
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Vertex,
        code: bytes(&words),
        registers,
    }
}

/// What channel x is exported as; a narrow element's range test (the channel where the
/// element is inside its V#, else 0) is looked through to the channel.
fn exported(binary: &ShaderBinary) -> ValueKind {
    let compiled = compile(binary).expect("compiles");
    assert!(support::spirv_val(&compiled.spirv), "spirv-val is required");
    let Some(Operation::Export { values, .. }) = compiled.ir.block.first() else {
        panic!("{:?}", compiled.ir.block);
    };
    let kind = |id: shader::ValueId| compiled.ir.values[id.0 as usize].kind.clone();
    match kind(values[0].expect("x")) {
        ValueKind::Select { if_true, .. } => kind(if_true),
        other => other,
    }
}

#[test]
fn without_a_format_the_load_is_refused_by_name() {
    let error = compile(&program(&[], false)).expect_err("no format");
    assert!(error.to_string().contains("comes from the V#"), "{error}");
}

#[test]
fn a_planning_compile_says_where_the_v_sharp_is() {
    let compiled = compile(&program(&[], true)).expect("compiles");
    assert_eq!(compiled.resources.untyped, [WordPath::user_data(8)]);
}

#[test]
fn each_format_and_select_compiles_as_the_v_sharp_says() {
    let xyzw = [4, 5, 6, 7];
    // 32_32_32_32 float, 32 uint, and an invalid data format (raw dwords): a buffer word.
    for word in [word3(xyzw, 7, 14), word3(xyzw, 4, 4), word3(xyzw, 0, 0)] {
        let kind = exported(&program(&[word], false));
        assert!(
            matches!(kind, ValueKind::BufferWord { .. }),
            "{word:08x}: {kind:?}"
        );
    }
    // Channel x selects zero, then one.
    let zero = exported(&program(&[word3([0, 5, 6, 7], 7, 14)], false));
    assert_eq!(zero, ValueKind::Constant(0));
    let one = exported(&program(&[word3([1, 5, 6, 7], 7, 14)], false));
    assert_eq!(one, ValueKind::Constant(1.0_f32.to_bits()));
    // Channel x selects w of a one-component format: w isn't there, so it is 1.0.
    let missing = exported(&program(&[word3([7, 5, 6, 7], 7, 4)], false));
    assert_eq!(missing, ValueKind::Constant(1.0_f32.to_bits()));
}

/// A 16-bit element (data format 2, uint) is a field of its dword: channel x is its 16 bits,
/// sign- or zero-extended (M7.md §14.6).
#[test]
fn a_narrow_element_is_read_as_a_field_of_its_dword() {
    let kind = exported(&program(&[word3([4, 4, 0, 0], 4, 2)], false));
    let ValueKind::Binary { op, .. } = kind else {
        panic!("a 16-bit uint element is not a field: {kind:?}");
    };
    assert_eq!(op, shader::BinaryOp::And);
    let signed = exported(&program(&[word3([4, 4, 0, 0], 5, 2)], false));
    assert!(
        matches!(
            signed,
            ValueKind::Binary {
                op: shader::BinaryOp::ShiftRightArithmetic,
                ..
            }
        ),
        "{signed:?}"
    );
    // 16_16_16_16 (data format 12) uint: a channel is a 16-bit field of one of its two dwords.
    let wide = exported(&program(&[word3([4, 4, 0, 0], 4, 12)], false));
    assert!(
        matches!(
            wide,
            ValueKind::Binary {
                op: shader::BinaryOp::And,
                ..
            }
        ),
        "{wide:?}"
    );
    // 8_8_8_8 (data format 10) unorm: one channel of its dword, u / 255.
    let rgba = exported(&program(&[word3([4, 4, 0, 0], 0, 10)], false));
    assert!(
        matches!(
            rgba,
            ValueKind::Binary {
                op: shader::BinaryOp::FloatDivide,
                ..
            }
        ),
        "{rgba:?}"
    );
    // The normalized formats read the same field as a float: (2s + 1) / 65535, s / 32767
    // clamped at -1, and u / 65535.
    for (number, op) in [
        (6, shader::BinaryOp::FloatDivide),
        (1, shader::BinaryOp::FloatMaximum),
        (0, shader::BinaryOp::FloatDivide),
    ] {
        let value = exported(&program(&[word3([4, 4, 0, 0], number, 12)], false));
        assert!(
            matches!(value, ValueKind::Binary { op: found, .. } if found == op),
            "number {number}: {value:?}"
        );
    }
    // 16_16_16_16 float (First Light's vertex fetch): a channel is a half, widened.
    let half = exported(&program(&[word3([4, 4, 0, 0], 7, 12)], false));
    assert!(
        matches!(
            half,
            ValueKind::Unary {
                op: shader::UnaryOp::HalfToFloat,
                ..
            }
        ),
        "{half:?}"
    );
}

#[test]
fn v_sharps_without_a_rule_are_refused_by_name() {
    let refused = |word: u32, reason: &str| {
        let error = UntypedFormat::of_gfx7(word).expect_err("refused");
        assert!(error.to_string().contains(reason), "{error}");
    };
    refused(1 << 30, "not a buffer's");
    refused(1 << 23, "lane number");
    refused(2, "component select 2");
    // A packed data format (8_8_8_8) is refused at the load.
    let error = compile(&program(&[word3([4, 5, 6, 7], 7, 10)], false)).expect_err("packed");
    assert!(error.to_string().contains("data format 10"), "{error}");
}
