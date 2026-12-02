//! The decision diagrams against evaluating each formula for every value of its atoms.

use super::{Diagram, FALSE, TRUE};

/// A formula: an atom, or an operation (0 AND, 1 OR, 2 XOR, 3 NOT) on earlier formulas.
#[derive(Clone, Copy)]
enum Formula {
    Atom(usize),
    Op(u8, usize, usize),
}

fn evaluate(formulas: &[Formula], index: usize, values: u32) -> bool {
    match formulas[index] {
        Formula::Atom(atom) => values >> atom & 1 == 1,
        Formula::Op(3, inner, _) => !evaluate(formulas, inner, values),
        Formula::Op(op, left, right) => {
            let (left, right) = (
                evaluate(formulas, left, values),
                evaluate(formulas, right, values),
            );
            [left && right, left || right, left != right][usize::from(op)]
        }
    }
}

fn empty() -> Diagram {
    Diagram {
        nodes: vec![(usize::MAX, FALSE, FALSE), (usize::MAX, TRUE, TRUE)],
        ..Diagram::default()
    }
}

/// Whether a diagram gives `values` the value true.
fn follow(diagram: &Diagram, mut node: usize, values: u32) -> bool {
    while node > TRUE {
        let (atom, low, high) = diagram.nodes[node];
        node = if values >> atom & 1 == 1 { high } else { low };
    }
    node == TRUE
}

#[test]
fn every_diagram_is_its_formula() {
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = |limit: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % limit
    };
    for round in 0..300 {
        let atoms = 1 + round % 10;
        let mut diagram = empty();
        let mut formulas = Vec::new();
        let mut nodes = Vec::new();
        for atom in 0..atoms {
            formulas.push(Formula::Atom(atom));
            nodes.push(diagram.node(atom, FALSE, TRUE).expect("a node"));
        }
        for _ in 0..40 {
            let (op, left, right) = (next(4) as u8, next(formulas.len()), next(formulas.len()));
            let node = match op {
                3 => diagram.apply(2, nodes[left], TRUE),
                _ => diagram.apply(op, nodes[left], nodes[right]),
            };
            formulas.push(Formula::Op(op, left, right));
            nodes.push(node.expect("within the limit"));
        }
        for (index, node) in nodes.iter().enumerate() {
            let mut constant = None;
            for values in 0..1_u32 << atoms {
                let expected = evaluate(&formulas, index, values);
                assert_eq!(follow(&diagram, *node, values), expected, "round {round}");
                constant = match constant {
                    None => Some(Some(expected)),
                    Some(Some(earlier)) if earlier == expected => Some(Some(earlier)),
                    _ => Some(None),
                };
            }
            // A diagram is reduced: a constant function is a terminal, and nothing else is.
            let terminal = constant.flatten().map(usize::from);
            assert_eq!(terminal.is_some(), *node <= TRUE, "round {round}");
            assert!(
                terminal.is_none_or(|terminal| terminal == *node),
                "round {round}"
            );
        }
    }
}
