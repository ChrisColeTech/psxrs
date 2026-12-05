//! The passes: block shape, definition order and types, folding, liveness, bindings.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    BinaryOp, Error, ExportTarget, Operation, Program, ShaderStage, Value, ValueId, ValueKind,
    ValueType, WordPath, compile, verify,
};
use support::{S_ENDPGM, export_x, vop1, vop2};

fn word(kind: ValueKind) -> Value {
    Value {
        ty: ValueType::U32,
        kind,
    }
}

fn export(value: u32) -> Operation {
    Operation::Export {
        target: ExportTarget::Parameter(0),
        values: [Some(ValueId(value)), None, None, None],
        guard: None,
    }
}

fn invalid(program: &Program) -> String {
    match verify(program) {
        Err(Error::InvalidIr(reason)) => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn block_must_end_exactly_once_at_its_end() {
    let constant = vec![word(ValueKind::Constant(1))];
    let empty = Program::default();
    assert!(invalid(&empty).contains("empty"));
    let unterminated = Program {
        values: constant.clone(),
        block: vec![export(0)],
        ..Program::default()
    };
    assert!(invalid(&unterminated).contains("one final end"));
    let early = Program {
        values: constant.clone(),
        block: vec![Operation::End, export(0), Operation::End],
        ..Program::default()
    };
    assert!(invalid(&early).contains("one final end"));
    let good = Program {
        values: constant,
        block: vec![export(0), Operation::End],
        ..Program::default()
    };
    verify(&good).expect("a well-formed block");
}

#[test]
fn values_are_defined_before_use_with_matching_types() {
    let add = |left: u32, right: u32| {
        word(ValueKind::Binary {
            op: BinaryOp::Add,
            left: ValueId(left),
            right: ValueId(right),
        })
    };
    let forward = Program {
        values: vec![add(1, 1), word(ValueKind::Constant(1))],
        block: vec![Operation::End],
        loops: Vec::new(),
        formatted: Vec::new(),
        untyped: Vec::new(),
        records: Vec::new(),
        requires: Vec::new(),
    };
    assert!(invalid(&forward).contains("topological"));

    let outside = Program {
        values: vec![word(ValueKind::Constant(1))],
        block: vec![export(7), Operation::End],
        loops: Vec::new(),
        formatted: Vec::new(),
        untyped: Vec::new(),
        records: Vec::new(),
        requires: Vec::new(),
    };
    assert!(invalid(&outside).contains("outside the arena"));

    // A buffer handle is not a register word.
    let buffer = Value {
        ty: ValueType::Buffer,
        kind: ValueKind::Buffer {
            descriptor: WordPath::user_data(0),
        },
    };
    let mistyped = Program {
        values: vec![buffer.clone(), add(0, 0)],
        block: vec![Operation::End],
        loops: Vec::new(),
        formatted: Vec::new(),
        untyped: Vec::new(),
        records: Vec::new(),
        requires: Vec::new(),
    };
    assert!(invalid(&mistyped).contains("expected U32"));
    let exported = Program {
        values: vec![buffer],
        block: vec![export(0), Operation::End],
        ..Program::default()
    };
    assert!(invalid(&exported).contains("expected U32"));

    // A kind declared with a type it does not produce.
    let wrong = Program {
        values: vec![Value {
            ty: ValueType::Vector4,
            kind: ValueKind::Constant(0),
        }],
        block: vec![Operation::End],
        loops: Vec::new(),
        formatted: Vec::new(),
        untyped: Vec::new(),
        records: Vec::new(),
        requires: Vec::new(),
    };
    assert!(invalid(&wrong).contains("its kind produces U32"));

    let component = Program {
        values: vec![
            Value {
                ty: ValueType::Image,
                kind: ValueKind::Image {
                    descriptor: WordPath::user_data(0),
                    short_descriptor: false,
                    shape: shader::ImageShape::Plane,
                },
            },
            word(ValueKind::Extract {
                vector: ValueId(0),
                component: 0,
            }),
        ],
        block: vec![Operation::End],
        loops: Vec::new(),
        formatted: Vec::new(),
        untyped: Vec::new(),
        records: Vec::new(),
        requires: Vec::new(),
    };
    assert!(invalid(&component).contains("expected Vector4"));
}

#[test]
fn folding_and_liveness_keep_only_what_an_effect_reaches() {
    // v1 = 3; v2 = v1 << 2 (folds to 12); v4 = 5 is never exported; exp param0 v2.
    let words = [
        vop1(385, 1, 131),
        vop2(282, 2, 130, 1),
        vop1(385, 4, 133),
        export_x(2)[0],
        export_x(2)[1],
        S_ENDPGM,
    ];
    let compiled = compile(&support::binary(ShaderStage::Vertex, &words)).expect("compiles");
    // Only the folded result is live: its operands and the unused constant are dropped.
    let constants: Vec<u32> = compiled.constants.iter().map(|(_, value)| *value).collect();
    assert_eq!(constants, [12]);
    assert!(compiled.resources.buffers.is_empty() && compiled.resources.images.is_empty());
    support::spirv_val(&compiled.spirv);
}
