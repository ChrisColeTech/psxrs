#![allow(clippy::expect_used)]

use gpu::formats::spirv::relink;

fn instruction(opcode: u32, operands: &[u32]) -> Vec<u32> {
    [&[(operands.len() as u32 + 1) << 16 | opcode], operands].concat()
}

/// A header and: two locations (ids 7 input, 8 output), a descriptor set and a binding on id
/// 9, then the three variables.
fn module() -> Vec<u32> {
    [
        vec![0x0723_0203, 0x0001_0300, 0, 16, 0],
        instruction(71, &[7, 30, 2]),
        instruction(71, &[8, 30, 2]),
        instruction(71, &[9, 34, 0]),
        instruction(71, &[9, 33, 5]),
        instruction(59, &[3, 7, 1]),
        instruction(59, &[4, 8, 3]),
        instruction(59, &[5, 9, 2]),
    ]
    .concat()
}

/// Only input locations and descriptor sets change; outputs, bindings and sizes stay.
#[test]
fn inputs_and_sets_are_rewritten_in_place() {
    let source = module();
    let linked = relink(&source, 1, &|location| Some(location + 4)).expect("relink");
    assert_eq!(linked.len(), source.len());
    let changed: Vec<usize> = (0..source.len())
        .filter(|index| linked[*index] != source[*index])
        .collect();
    assert_eq!(changed, [8, 16], "the input's location and the set");
    assert_eq!((linked[8], linked[16]), (6, 1));
    assert_eq!(relink(&source, 0, &Some).expect("identity"), source);
}

/// A location with no source, a module without a header and a truncated instruction are
/// errors that say so.
#[test]
fn unlinkable_modules_are_refused() {
    let source = module();
    let error = relink(&source, 1, &|_| None).expect_err("no source");
    assert!(error.to_string().contains("input location 2 has no source"));
    assert!(relink(&[1, 2, 3, 4, 5], 0, &Some).is_err());
    let mut cut = source.clone();
    cut.truncate(source.len() - 1);
    let error = relink(&cut, 0, &Some).expect_err("truncated");
    assert!(error.to_string().contains("at word 29"), "{error}");
    let mut zero = source;
    zero[5] = 71;
    assert!(relink(&zero, 0, &Some).is_err(), "a zero word count");
}
