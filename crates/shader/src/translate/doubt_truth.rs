//! Whether lane bits imply another, exactly. A lane bit is made of ANDs, ORs, XORs, NOTs,
//! selects and flags over other bits: compares, loop variables and the like, which are its
//! atoms here. Each bit becomes a reduced, ordered decision diagram over those atoms, which
//! is the same diagram for the same function, so an implication holds when "the premises and
//! not the bit" is the diagram of false. A diagram that grows past a limit gives "no", which
//! only refuses more. This makes no IR value.

use std::collections::HashMap;

use super::Translator;
use crate::model::{LogicOp, ValueId, ValueKind, ValueType};

/// The most diagram nodes built for one question.
const NODES: usize = 1 << 16;
const FALSE: usize = 0;
const TRUE: usize = 1;

#[cfg(test)]
#[path = "doubt_truth_tests.rs"]
mod tests;

/// The diagrams of one question. Node 0 is false and node 1 true; any other is an atom's
/// number and the nodes for that atom false and true.
#[derive(Default)]
struct Diagram {
    nodes: Vec<(usize, usize, usize)>,
    unique: HashMap<(usize, usize, usize), usize>,
    atoms: HashMap<ValueId, usize>,
    built: HashMap<ValueId, usize>,
    memo: HashMap<(u8, usize, usize), usize>,
}

impl Diagram {
    fn node(&mut self, atom: usize, low: usize, high: usize) -> Option<usize> {
        if low == high {
            return Some(low);
        }
        if let Some(found) = self.unique.get(&(atom, low, high)) {
            return Some(*found);
        }
        if self.nodes.len() == NODES {
            return None;
        }
        self.nodes.push((atom, low, high));
        self.unique.insert((atom, low, high), self.nodes.len() - 1);
        Some(self.nodes.len() - 1)
    }

    fn atom_of(&self, node: usize) -> usize {
        if node <= TRUE {
            usize::MAX
        } else {
            self.nodes[node].0
        }
    }

    /// `op` is 0 for AND, 1 for OR and 2 for XOR.
    fn apply(&mut self, op: u8, left: usize, right: usize) -> Option<usize> {
        if left <= TRUE && right <= TRUE {
            let (left, right) = (left == TRUE, right == TRUE);
            let value = [left && right, left || right, left != right][usize::from(op)];
            return Some(usize::from(value));
        }
        if let Some(found) = self.memo.get(&(op, left, right)) {
            return Some(*found);
        }
        let atom = self.atom_of(left).min(self.atom_of(right));
        let split = |this: &Self, node: usize| match this.atom_of(node) == atom {
            true => (this.nodes[node].1, this.nodes[node].2),
            false => (node, node),
        };
        let ((left_low, left_high), (right_low, right_high)) =
            (split(self, left), split(self, right));
        let low = self.apply(op, left_low, right_low)?;
        let high = self.apply(op, left_high, right_high)?;
        let found = self.node(atom, low, high)?;
        self.memo.insert((op, left, right), found);
        Some(found)
    }
}

impl Translator<'_> {
    fn diagram(&self, diagram: &mut Diagram, id: ValueId) -> Option<usize> {
        if let Some(found) = diagram.built.get(&id) {
            return Some(*found);
        }
        let value = self.program.values.get(id.0 as usize)?;
        let found = match (&value.kind, value.ty) {
            (ValueKind::Flag(value), _) => usize::from(*value),
            (ValueKind::Logic { op, left, right }, _) => {
                let (left, right) = (
                    self.diagram(diagram, *left)?,
                    self.diagram(diagram, *right)?,
                );
                let op = match op {
                    LogicOp::And => 0,
                    LogicOp::Or => 1,
                    LogicOp::Xor => 2,
                };
                diagram.apply(op, left, right)?
            }
            (ValueKind::LogicNot { value }, _) => {
                let value = self.diagram(diagram, *value)?;
                diagram.apply(2, value, TRUE)?
            }
            (
                ValueKind::Select {
                    condition,
                    if_true,
                    if_false,
                },
                ValueType::Bool,
            ) => {
                let condition = self.diagram(diagram, *condition)?;
                let (if_true, if_false) = (
                    self.diagram(diagram, *if_true)?,
                    self.diagram(diagram, *if_false)?,
                );
                let not = diagram.apply(2, condition, TRUE)?;
                let taken = diagram.apply(0, condition, if_true)?;
                let other = diagram.apply(0, not, if_false)?;
                diagram.apply(1, taken, other)?
            }
            _ => {
                let next = diagram.atoms.len();
                let atom = *diagram.atoms.entry(id).or_insert(next);
                diagram.node(atom, FALSE, TRUE)?
            }
        };
        diagram.built.insert(id, found);
        Some(found)
    }

    /// Whether `bit` holds in every lane where all of `premises` do.
    pub(super) fn entails(&self, premises: &[ValueId], bit: ValueId) -> bool {
        let mut diagram = Diagram {
            nodes: vec![(usize::MAX, FALSE, FALSE), (usize::MAX, TRUE, TRUE)],
            unique: HashMap::new(),
            atoms: HashMap::new(),
            built: HashMap::new(),
            memo: HashMap::new(),
        };
        let mut found = || {
            let mut all = TRUE;
            for premise in premises {
                let premise = self.diagram(&mut diagram, *premise)?;
                all = diagram.apply(0, all, premise)?;
            }
            let bit = self.diagram(&mut diagram, bit)?;
            let not = diagram.apply(2, bit, TRUE)?;
            diagram.apply(0, all, not)
        };
        found() == Some(FALSE)
    }
}
