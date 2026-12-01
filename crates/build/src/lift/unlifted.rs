//! Direct jumps and switch cases whose target no lifted function holds or starts at: a certain
//! stop when one is reached, so the build counts them (GTA VI's first run ended at one).

use std::collections::{BTreeSet, HashSet};

use translator::{DecodedFunction, leaving_targets};

use super::model::UnliftedJumps;

/// `data` holds the starts of the demand functions that are not among the proven code; their
/// jumps are decoded data and are counted apart.
pub fn count(functions: &[DecodedFunction], data: &BTreeSet<u64>) -> UnliftedJumps {
    let starts: HashSet<u64> = functions.iter().map(|function| function.start).collect();
    let mut counts = UnliftedJumps::default();
    let mut targets = BTreeSet::new();
    let mut data_targets = BTreeSet::new();
    for function in functions {
        for target in leaving_targets(function) {
            if starts.contains(&target) {
                continue;
            }
            if data.contains(&function.start) {
                counts.data_sites += 1;
                data_targets.insert(target);
            } else {
                counts.sites += 1;
                targets.insert(target);
            }
        }
    }
    counts.targets = targets.len() as u64;
    counts.data_targets = data_targets.len() as u64;
    counts
}

#[cfg(test)]
#[path = "tests/unlifted.rs"]
mod tests;
