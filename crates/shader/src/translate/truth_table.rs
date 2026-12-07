//! Lane bits by their truth tables. Branches that meet again OR their edges into a predicate
//! the rejoin rule (`predicates.rs`) only sees through one level: GTA VI's mesh programs nest
//! `s_cbranch_execz` skips so that the predicate after them is `((c AND (c AND d)) OR NOT c)
//! OR (c AND NOT (c AND d))`, which is always true but isn't written so.
//!
//! A bit made of ANDs, ORs, XORs and NOTs of at most `ATOMS` other bits (compares, selects,
//! anything not a logic operation) is evaluated for every assignment of those bits. Taking
//! them as free is sound: what holds for every assignment holds for the ones the program can
//! make. An OR that is always true is the bit `true`, and one that is always its left or right
//! side is that side. gfx10 only, so the PS4 modules keep their form.

use std::collections::HashMap;

use crate::model::{Error, Generation, LogicOp, ValueId, ValueKind};
use crate::translate::Translator;

/// At most this many free bits: 2^12 assignments, 64 words a table.
const ATOMS: usize = 12;
/// At most this many logic operations in one bit.
const NODES: usize = 256;
/// At most this many parts of the two sides are tried as the result.
const PARTS: usize = 32;
const WORDS: usize = (1 << ATOMS) / 64;

type Table = [u64; WORDS];

/// The table of free bit `index`: set in the assignments whose bit `index` is set.
fn atom_table(index: usize) -> Table {
    let mut table = [0; WORDS];
    for (word, slot) in table.iter_mut().enumerate() {
        for bit in 0..64 {
            if ((word * 64 + bit) >> index) & 1 == 1 {
                *slot |= 1 << bit;
            }
        }
    }
    table
}

#[derive(Default)]
struct Tables {
    atoms: HashMap<ValueId, usize>,
    done: HashMap<ValueId, Table>,
}

impl Translator<'_> {
    /// `left OR right` when its table shows it is `true` or one of its sides.
    pub(super) fn or_by_table(
        &mut self,
        left: ValueId,
        right: ValueId,
    ) -> Result<Option<ValueId>, Error> {
        if self.binary.generation != Generation::Gfx10 {
            return Ok(None);
        }
        let mut tables = Tables::default();
        let (Some(one), Some(other)) = (
            self.table(left, &mut tables),
            self.table(right, &mut tables),
        ) else {
            return Ok(None);
        };
        // Every assignment of the free bits is a place in the table (the ones past the bits
        // used repeat the others).
        let either: Table = std::array::from_fn(|i| one[i] | other[i]);
        if either == [u64::MAX; WORDS] {
            return self.flag(true).map(Some);
        }
        if either == one {
            return Ok(Some(left));
        }
        if either == other {
            return Ok(Some(right));
        }
        // The cases of a branch put together are what they were split from: one of the
        // conjuncts both sides share.
        let mut open = vec![left, right];
        let mut seen = std::collections::HashSet::new();
        while let Some(part) = open.pop() {
            if !seen.insert(part) || seen.len() > PARTS {
                continue;
            }
            if part != left && part != right && self.table(part, &mut tables) == Some(either) {
                return Ok(Some(part));
            }
            open.extend(self.conjunction(part).into_iter().flatten());
        }
        Ok(None)
    }

    /// The truth table of `id`, or `None` past the limits.
    fn table(&self, id: ValueId, tables: &mut Tables) -> Option<Table> {
        if let Some(done) = tables.done.get(&id) {
            return Some(*done);
        }
        if tables.done.len() >= NODES {
            return None;
        }
        let table = match self.kind_of(id)? {
            ValueKind::Flag(value) => [if *value { u64::MAX } else { 0 }; WORDS],
            ValueKind::LogicNot { value } => self.table(*value, tables)?.map(|word| !word),
            ValueKind::Logic { op, left, right } => {
                let (op, left, right) = (*op, *left, *right);
                let (a, b) = (self.table(left, tables)?, self.table(right, tables)?);
                std::array::from_fn(|i| match op {
                    LogicOp::And => a[i] & b[i],
                    LogicOp::Or => a[i] | b[i],
                    LogicOp::Xor => a[i] ^ b[i],
                })
            }
            _ => {
                let count = tables.atoms.len();
                let index = *tables.atoms.entry(id).or_insert(count);
                if index >= ATOMS {
                    return None;
                }
                atom_table(index)
            }
        };
        tables.done.insert(id, table);
        Some(table)
    }
}
