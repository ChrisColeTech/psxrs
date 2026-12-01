//! Direct jumps, switch cases and function ends that continue where no lifted function holds or
//! starts: a certain stop when one is reached, so the build counts them (GTA VI's first run ended
//! at one). An end after a call is a stop only if the call returns. Most of those calls never do,
//! but nothing proves it, so these ends are counted apart and do not hide the others.

use std::collections::{BTreeSet, HashSet};

use translator::{DecodedFunction, end_after_call, leaving_targets};

use super::model::UnliftedJumps;

/// `data` holds the starts of the demand functions that are not among the proven code; their
/// jumps and ends are decoded data and are counted apart.
pub fn count(functions: &[DecodedFunction], data: &BTreeSet<u64>) -> UnliftedJumps {
    let starts: HashSet<u64> = functions.iter().map(|function| function.start).collect();
    let mut counts = UnliftedJumps::default();
    let mut targets = BTreeSet::new();
    let mut data_targets = BTreeSet::new();
    let mut call_targets = BTreeSet::new();
    for function in functions {
        let leaving = leaving_targets(function).into_iter();
        let leaving = leaving.map(|target| (target, false));
        let end = end_after_call(function).map(|end| (end, true));
        for (target, after_call) in leaving.chain(end) {
            if starts.contains(&target) {
                continue;
            }
            if data.contains(&function.start) {
                counts.data_sites += 1;
                data_targets.insert(target);
            } else if after_call {
                counts.call_sites += 1;
                call_targets.insert(target);
            } else {
                counts.sites += 1;
                targets.insert(target);
            }
        }
    }
    counts.targets = targets.len() as u64;
    counts.data_targets = data_targets.len() as u64;
    counts.call_targets = call_targets.len() as u64;
    counts
}

#[cfg(test)]
#[path = "tests/unlifted.rs"]
mod tests;
