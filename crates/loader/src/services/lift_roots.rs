//! The roots every lifted function starts at. A demand function keeps only the instructions
//! between its root and the next one, so a jump out of that range needs a function at its
//! target: GTA VI's interpreter at `0x1401f43b0` is one function whose handlers are relocated
//! addresses, and they jump to each other's shared tails (`0x1401f45a6` to `0x1401f486e`).
//!
//! Relocations also point at data beside the code, and text decodes: `pl11_weapon0` is
//! `jo +0x6c; ...` (Burst Re:Newal `0x14043af3f`). So a jump is followed only when the function
//! and the target both lie among the proven code; every jump of a decoded string fails this.

use std::collections::{BTreeMap, BTreeSet};

use crate::analysis::cfg::Analysis;
use crate::analysis::cross_jumps::{Jumps, direct_target};
use crate::analysis::taken_roots::taken_code_roots;
use crate::model::{ElfImage, Error, LiftFunction};

/// The strong roots, split where a transfer enters a function's body, and the demand functions
/// (from `demand_seeds` and the code whose address the code takes, `taken_roots`).
pub fn resolve(
    image: &ElfImage,
    data: &[u8],
    strong: &Analysis,
    demand_seeds: impl IntoIterator<Item = u64>,
) -> Result<(BTreeSet<u64>, Vec<LiftFunction>), Error> {
    let code = &strong.code_extents;
    let jumps = Jumps::new(image, data, code, &strong.tables)?;
    let span = span(strong);
    let mut roots = jumps.split(image, &strong.functions, code);
    let mut seeds: BTreeSet<u64> = demand_seeds.into_iter().collect();
    seeds.extend(taken_code_roots(image, data, code, span.clone()));
    loop {
        let seeded = seeds.iter().copied();
        let mut functions = super::lift_demand::discover(image, data, seeded, &roots)?;
        for function in &mut functions {
            function.in_code = span.contains(&function.start);
        }
        let starts: BTreeSet<u64> = functions.iter().map(|function| function.start).collect();
        let missing: BTreeSet<u64> = functions
            .iter()
            .filter(|function| function.in_code)
            .flat_map(escapes)
            .filter(|target| {
                span.contains(target)
                    && !roots.contains(target)
                    && !starts.contains(target)
                    && !seeds.contains(target)
            })
            .collect();
        if missing.is_empty() {
            return Ok((roots, functions));
        }
        let (inside, unseen): (BTreeSet<u64>, BTreeSet<u64>) =
            missing.iter().partition(|target| code.contains_key(target));
        seeds.extend(unseen);
        if !inside.is_empty() {
            roots.extend(inside);
            roots = jumps.split(image, &roots, code);
        }
    }
}

/// From the first proven function to the last proven instruction. What only landing pads lead to
/// does not count: data after the code would be followed as code if it reached past it.
pub fn span(strong: &Analysis) -> std::ops::Range<u64> {
    let start = strong.functions.first().copied().unwrap_or(0);
    let last = strong.code_extents.last_key_value();
    let last = last.map_or(start, |(address, size)| address + *size as u64);
    start..strong.code_end.unwrap_or(last)
}

/// Where a function's direct jumps and table cases leave its instructions.
fn escapes(function: &LiftFunction) -> Vec<u64> {
    let own: BTreeMap<u64, ()> = function
        .instructions
        .iter()
        .map(|instruction| (instruction.address, ()))
        .collect();
    let direct = function
        .instructions
        .iter()
        .filter_map(|instruction| direct_target(instruction.address, &instruction.bytes));
    let cases = function
        .tables
        .iter()
        .flat_map(|table| table.targets.iter().copied());
    direct
        .chain(cases)
        .filter(|target| !own.contains_key(target))
        .collect()
}

#[cfg(test)]
#[path = "tests/lift_roots.rs"]
mod tests;
