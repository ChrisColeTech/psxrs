#![allow(clippy::expect_used)]

//! A table variable moved to its own set, the other variables left where they were.

use super::moved;

/// `OpDecorate target decoration literal`.
fn decorate(target: u32, decoration: u32, literal: u32) -> [u32; 4] {
    [4 << 16 | 71, target, decoration, literal]
}

fn module() -> Vec<u32> {
    let mut words = vec![0x0723_0203, 0x0001_0300, 0, 10, 0];
    for it in [
        decorate(7, 33, 3),
        decorate(7, 34, 1),
        decorate(8, 33, 4),
        decorate(8, 34, 1),
    ] {
        words.extend(it);
    }
    words
}

#[test]
fn a_table_variable_moves_to_its_set_at_binding_0() {
    let words = module();
    let linked = moved(&words, &[(3, 2)]).expect("moved");
    assert_eq!(linked[5..9], decorate(7, 33, 0));
    assert_eq!(linked[9..13], decorate(7, 34, 2));
    assert_eq!(linked[13..], words[13..]);
    assert_eq!(moved(&words, &[]).expect("unmoved"), words);
}

#[test]
fn a_binding_no_variable_has_is_refused() {
    let error = moved(&module(), &[(9, 2)]).expect_err("refused");
    assert!(error.to_string().contains("binding 9"), "{error}");
}
