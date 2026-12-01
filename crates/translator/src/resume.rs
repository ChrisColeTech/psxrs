//! The points inside functions where the guest can continue after a nonlocal transfer.

use std::collections::{BTreeMap, BTreeSet};

use crate::DecodedFunction;

/// Each point that is an instruction of a lifted function, with that function's start, in order.
/// A function's start needs none: the dispatcher enters there. If several functions hold a point,
/// the first one is used.
pub fn resume_owners(functions: &[DecodedFunction], points: &BTreeSet<u64>) -> Vec<(u64, u64)> {
    let starts: BTreeSet<u64> = functions.iter().map(|function| function.start).collect();
    let mut owners = BTreeMap::new();
    for function in functions {
        for point in points_in(function, points) {
            if !starts.contains(&point) {
                owners.entry(point).or_insert(function.start);
            }
        }
    }
    owners.into_iter().collect()
}

/// The points among the function's instructions.
pub fn points_in(function: &DecodedFunction, points: &BTreeSet<u64>) -> BTreeSet<u64> {
    let instructions = function.instructions.iter().map(|i| i.ip());
    instructions.filter(|ip| points.contains(ip)).collect()
}
