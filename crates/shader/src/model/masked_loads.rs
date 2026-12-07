//! Loads of a stored image that no store can meet, by a mask image (GTA VI's `8bf45af5`, a
//! hole-filling filter: each thread whose texel the mask marks as a hole loads its
//! neighbours of the image it also stores to, and uses only those the mask marks valid).
//!
//! The race is real only for a loaded texel some thread stores to. The proof, per load `V`
//! of the stored image `B` at coordinates `C`, with a mask image `M` that the module never
//! stores to and a word `W` (the same value everywhere):
//!
//! 1. *`V` is used only where the mask bit is set.* With the lane bit "`W & M(C)` isn't zero"
//!    taken as false, nothing that reaches an effect (a store's coordinates, values or guard,
//!    an atomic, a shared word, an export) depends on `V` (`reaches`): a select whose
//!    condition is then false takes its other arm, a bit that is then constant is no
//!    dependence.
//! 2. *Every store to `B` happens only where the mask bit is clear.* With the same lane bit
//!    taken as true at the store's coordinates, each store's guard is false (`unreached`).
//!
//! A thread's load of the texel `X` that another thread's (or its own) store writes would
//! need the mask bit of `X` set (1) and clear (2). `M` has no stores, and the check refuses
//! stores that overlap what another binding loads, so `M` doesn't change. The loads are not
//! then placed (`dispatch_texels.rs`): one outside the image gives 0, as on the console.
//! A mask read under a lane bit `c` only means the bit where `c` holds: both cases, `c` and
//! the bit assumed, and `c` false, must give the result. A program with loops is not
//! examined: its carried values aren't in operand order.

use super::masked_atoms::{Atom, Bit, atoms, evaluate, kind};
use super::masked_reach::{Assumed, reaches};
use super::memory_access::{MemoryAccess, Place};
use super::{Operation, Program, ValueId, ValueKind};

/// The cases whose results together cover every lane, for atoms read under one lane bit:
/// the bit's value in the lanes where it holds (`bit_set`), and where it doesn't.
fn cases(group: &[&Atom], bit_set: bool) -> Vec<Assumed> {
    let nodes = group.iter().map(|it| (it.node, it.set_when == bit_set));
    let mut nodes: Assumed = nodes.collect();
    let Some(when) = group.first().and_then(|it| it.when) else {
        return vec![nodes];
    };
    nodes.push((when, true));
    vec![nodes, vec![(when, false)]]
}

/// The atoms, by the lane bit they are read under.
fn groups<'a>(atoms: &[&'a Atom]) -> Vec<Vec<&'a Atom>> {
    let mut groups: Vec<Vec<&Atom>> = Vec::new();
    for atom in atoms {
        match groups.iter_mut().find(|it| it[0].when == atom.when) {
            Some(group) => group.push(atom),
            None => groups.push(vec![*atom]),
        }
    }
    groups
}

/// Whether every store to `image` is guarded false where the mask bit of its texel is set.
fn unreached(program: &Program, image: ValueId, ours: &[&Atom]) -> bool {
    for operation in &program.block {
        let (coordinates, guard) = match operation {
            Operation::StoreTexel {
                image: to,
                coordinates,
                guard,
                ..
            } if *to == image => (coordinates, guard),
            Operation::AtomicTexel { image: to, .. } if *to == image => return false,
            _ => continue,
        };
        let Some(guard) = guard else { return false };
        let here: Vec<&Atom> = ours
            .iter()
            .copied()
            .filter(|it| it.coordinates == *coordinates)
            .collect();
        let holds = |group: &Vec<&Atom>| {
            let cases = cases(group, true);
            cases
                .iter()
                .all(|set| evaluate(program, set)[guard.0 as usize] == Bit::No)
        };
        if !groups(&here).iter().any(holds) {
            return false;
        }
    }
    true
}

/// Whether the image `id` is stored to or updated.
fn written(program: &Program, id: ValueId) -> bool {
    let writes = |operation: &Operation| match operation {
        Operation::StoreTexel { image, .. } | Operation::AtomicTexel { image, .. } => *image == id,
        _ => false,
    };
    program.block.iter().any(writes)
}

/// The texel loads of `accesses` that the proof shows no store meets.
pub(super) fn proven(program: &Program, accesses: &[MemoryAccess]) -> Vec<ValueId> {
    if !program.loops.is_empty() {
        return Vec::new();
    }
    let all = atoms(program);
    let mut proven = Vec::new();
    for access in accesses.iter().filter(|it| !it.stores) {
        let (Place::Texel(..), Some(load)) = (access.place, access.value) else {
            continue;
        };
        let Some(ValueKind::Texel {
            image,
            coordinates,
            lod: None,
        }) = kind(program, load)
        else {
            continue;
        };
        if !written(program, *image) {
            continue;
        }
        // The mask images and words this load's coordinates have a bit for.
        let mut pairs: Vec<(ValueId, ValueId)> = Vec::new();
        for atom in all.iter().filter(|it| it.coordinates == *coordinates) {
            let pair = (atom.mask, atom.word);
            if atom.mask != *image && !written(program, atom.mask) && !pairs.contains(&pair) {
                pairs.push(pair);
            }
        }
        for (mask, word) in pairs {
            let ours: Vec<&Atom> = (all.iter())
                .filter(|it| it.mask == mask && it.word == word)
                .collect();
            let here: Vec<&Atom> = ours
                .iter()
                .copied()
                .filter(|it| it.coordinates == *coordinates)
                .collect();
            let unused = |group: &Vec<&Atom>| {
                let cases = cases(group, false);
                let reached = |set: &Assumed| reaches(program, load, set, &evaluate(program, set));
                !cases.iter().any(reached)
            };
            if groups(&here).iter().any(unused) && unreached(program, *image, &ours) {
                proven.push(load);
                break;
            }
        }
    }
    proven
}
