//! Slice 2: the full-screen copy pair, from machine code to validated SPIR-V.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::Op;
use shader::{
    BinaryOp, Error, ExportTarget, Input, Interpolation, Operation, ShaderRegisters, ShaderStage,
    ValueKind, ValueType, compile, decode, disassemble,
};

fn opcodes(words: &[u32]) -> Vec<u16> {
    let mut result = Vec::new();
    let mut offset = 5;
    while offset < words.len() {
        result.push(words[offset] as u16);
        offset += (words[offset] >> 16) as usize;
    }
    result
}

#[test]
fn vertex_shader_builds_positions_from_the_vertex_id() {
    let binary = support::copy_vertex();
    assert_eq!(
        disassemble(binary.generation, &binary.code)
            .expect("decodes")
            .len(),
        13
    );
    let program = decode(&binary).expect("translates");
    let [position, parameter, Operation::End] = program.block.as_slice() else {
        panic!("{:?}", program.block);
    };
    let Operation::Export { target, values, .. } = position else {
        panic!("{position:?}");
    };
    assert_eq!(*target, ExportTarget::Position(0));
    // x = (float(id & 1) * 2.0) * 2.0 + -1.0
    let kind = |id: shader::ValueId| &program.values[id.0 as usize].kind;
    let ValueKind::Binary { op, left, right } = kind(values[0].expect("x")) else {
        panic!("x is not an add");
    };
    assert_eq!(*op, BinaryOp::FloatAdd);
    assert_eq!(*kind(*right), ValueKind::Constant((-1.0_f32).to_bits()));
    assert!(matches!(
        kind(*left),
        ValueKind::Binary {
            op: BinaryOp::FloatMultiply,
            ..
        }
    ));
    assert_eq!(*kind(values[2].expect("z")), ValueKind::Constant(0));
    assert_eq!(
        *kind(values[3].expect("w")),
        ValueKind::Constant(1.0_f32.to_bits())
    );
    assert!(matches!(
        parameter,
        Operation::Export {
            target: ExportTarget::Parameter(0),
            ..
        }
    ));
    let vertex_ids = program
        .values
        .iter()
        .filter(|value| value.kind == ValueKind::Input(Input::VertexId))
        .count();
    assert_eq!(vertex_ids, 1);
}

#[test]
fn pixel_shader_samples_the_user_data_texture() {
    let compiled = compile(&support::copy_pixel()).expect("compiles");
    let [Operation::Export { target, values, .. }, Operation::End] = compiled.ir.block.as_slice()
    else {
        panic!("{:?}", compiled.ir.block);
    };
    assert_eq!(*target, ExportTarget::RenderTarget(0));
    let kind = |id: shader::ValueId| &compiled.ir.values[id.0 as usize].kind;
    let mut sample = None;
    for (component, value) in values.iter().enumerate() {
        let ValueKind::Extract {
            vector,
            component: c,
        } = kind(value.expect("rgba"))
        else {
            panic!("channel {component} is not a sample component");
        };
        assert_eq!(usize::from(*c), component);
        assert_eq!(*sample.get_or_insert(*vector), *vector);
    }
    let sample = sample.expect("a sample");
    assert_eq!(compiled.ir.values[sample.0 as usize].ty, ValueType::Vector4);
    let ValueKind::Sample { coordinates, .. } = kind(sample) else {
        panic!("not a sample");
    };
    for (channel, coordinate) in coordinates.iter().enumerate() {
        let expected = ValueKind::Attribute {
            index: 0,
            channel: channel as u8,
            mode: Interpolation::PerspectiveCenter,
        };
        assert_eq!(*kind(*coordinate), expected);
    }
    // Bindings: images before samplers, each by user-data position.
    let (images, samplers) = (&compiled.resources.images, &compiled.resources.samplers);
    assert!(compiled.resources.buffers.is_empty());
    assert_eq!((images.len(), samplers.len()), (1, 1));
    assert_eq!((images[0].location.register, images[0].binding), (0, 0));
    assert_eq!(images[0].descriptor.expect("inline T#")[3], 0x9000_0000);
    assert_eq!((samplers[0].location.register, samplers[0].binding), (8, 1));
}

#[test]
fn both_modules_have_the_stage_interface_and_validate() {
    let vertex = compile(&support::copy_vertex())
        .expect("vertex compiles")
        .spirv;
    let pixel = compile(&support::copy_pixel())
        .expect("pixel compiles")
        .spirv;
    let (vertex_ops, pixel_ops) = (opcodes(&vertex), opcodes(&pixel));
    let count = |ops: &[u16], op: Op| ops.iter().filter(|&&o| o == op as u16).count();
    assert_eq!(count(&vertex_ops, Op::EntryPoint), 1);
    assert_eq!(
        count(&vertex_ops, Op::Store),
        2,
        "position and one parameter"
    );
    assert_eq!(count(&vertex_ops, Op::ConvertUToF), 2);
    assert_eq!(count(&vertex_ops, Op::ExecutionMode), 0);
    assert_eq!(count(&pixel_ops, Op::ImageSampleImplicitLod), 1);
    assert_eq!(count(&pixel_ops, Op::SampledImage), 1);
    assert_eq!(count(&pixel_ops, Op::ExecutionMode), 1, "origin upper left");
    assert_eq!(count(&pixel_ops, Op::Store), 1);
    // Dead values are not emitted: m0's copy of s12 and the v_interp_p1 halves.
    assert_eq!(
        count(&pixel_ops, Op::Load),
        4,
        "two attribute loads, image, sampler"
    );
    let validated = support::spirv_val(&vertex) && support::spirv_val(&pixel);
    if std::env::var_os("PSXRS_REQUIRE_SPIRV_VAL").is_some() {
        assert!(validated, "spirv-val was required but is not installed");
    }
}

fn refused(binary: &shader::ShaderBinary) -> (usize, &'static str) {
    match compile(binary) {
        Err(Error::Decode { offset, field, .. }) => (offset, field),
        other => panic!("{other:?}"),
    }
}

#[test]
fn pixel_shader_failures_are_named() {
    // Without SPI_PS_INPUT_ENA no barycentric is loaded: the first v_interp names its source.
    let mut no_inputs = support::copy_pixel();
    no_inputs.registers = ShaderRegisters::graphics(support::COPY_USER_DATA.to_vec(), 0);
    assert_eq!(refused(&no_inputs), (4, "interpolation"));

    // With perspective-sample also enabled, v0/v1 hold the sample-mode pair (inputs pack in bit
    // order), so the same code reads a per-sample attribute.
    let mut shifted = support::copy_pixel();
    shifted.registers.ps_input_enable = 0b11;
    let compiled = compile(&shifted).expect("v0/v1 are the sample-mode pair");
    let per_sample = compiled.ir.values.iter().any(|value| {
        matches!(
            value.kind,
            ValueKind::Attribute {
                mode: Interpolation::PerspectiveSample,
                ..
            }
        )
    });
    assert!(per_sample);
    support::spirv_val(&compiled.spirv);

    // A p2 whose destination was not prepared by its p1.
    let mut words = support::COPY_PIXEL.to_vec();
    words.remove(1);
    assert_eq!(
        refused(&support::binary(ShaderStage::Pixel, &words)),
        (4, "interpolation")
    );

    // The sampler operand moved to s[12:15], which the T# and S# words do not reach.
    let mut words = support::COPY_PIXEL.to_vec();
    words[6] = 0x0060_0002;
    let moved = compile(&support::binary(ShaderStage::Pixel, &words));
    assert!(matches!(
        moved,
        Err(Error::MissingUserSgpr {
            base: 12,
            available: 0
        })
    ));

    // A T# whose type has no rule (14 is 2D MSAA) is refused with its type.
    let mut line = support::copy_pixel();
    line.registers.user_sgprs[3] = 0xe000_0000;
    let error = compile(&line).expect_err("2D MSAA images are not translated");
    assert!(error.to_string().contains("has type 14"), "{error}");
    // A cube (11) is addressed by face: a third coordinate in v4, which nothing wrote.
    let mut cube = support::copy_pixel();
    cube.registers.user_sgprs[3] = 0xb000_0000;
    assert_eq!(refused(&cube), (20, "register"));

    // An S# register overwritten before the sample is no longer user data.
    let mut words = vec![0xbe88_0380]; // s_mov_b32 s8, 0
    words.extend_from_slice(&support::COPY_PIXEL);
    assert_eq!(
        refused(&support::binary(ShaderStage::Pixel, &words)),
        (24, "resource descriptor")
    );
}
