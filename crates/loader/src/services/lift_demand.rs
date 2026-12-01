//! Demand functions: code reached only through roots the strong analysis cannot prove (hash-qualified
//! demand roots, init arrays, relocation targets). Every demand root is found first; then each demand
//! function runs from its root to the nearest following root of either kind, strong or demand, so no
//! instruction belongs to two demand functions however densely the roots are packed (G13).

use std::collections::{BTreeMap, BTreeSet};

use crate::analysis::{bounds, cfg};
use crate::formats::address;
use crate::model::{ElfImage, Error, LiftFunction, LiftInstruction};

pub fn discover(
    image: &ElfImage,
    data: &[u8],
    initial: impl IntoIterator<Item = u64>,
    strong: &BTreeSet<u64>,
) -> Result<Vec<LiftFunction>, Error> {
    let demand = demand_roots(image, data, initial, strong)?;
    let every_root: BTreeSet<u64> = strong.union(&demand).copied().collect();
    let extents = bounds::Extents::new(image);
    let mut functions = Vec::new();
    for &root in &demand {
        let analysis = cfg::analyze_function(image, data, root)?;
        let end = extents
            .demand_end(image, root, strong)
            .min(next_root(&every_root, root));
        let instructions = instructions(image, data, root, end, &analysis.code_extents)?;
        if instructions.is_empty() {
            continue;
        }
        functions.push(LiftFunction {
            start: root,
            end: instructions.last().map_or(root, |instruction| {
                instruction.address + instruction.bytes.len() as u64
            }),
            resumable: false,
            in_code: false,
            tables: super::lift::tables_of(&instructions, &analysis.tables),
            instructions,
        });
    }
    Ok(functions)
}

/// The closure of the demand seeds under direct calls, without the strong roots.
fn demand_roots(
    image: &ElfImage,
    data: &[u8],
    initial: impl IntoIterator<Item = u64>,
    strong: &BTreeSet<u64>,
) -> Result<BTreeSet<u64>, Error> {
    let mut pending: BTreeSet<u64> = initial
        .into_iter()
        .filter(|root| !strong.contains(root))
        .collect();
    let mut demand = BTreeSet::new();
    while let Some(root) = pending.pop_first() {
        if strong.contains(&root) || !demand.insert(root) {
            continue;
        }
        let analysis = cfg::analyze_function(image, data, root)?;
        pending.extend(
            analysis
                .functions
                .into_iter()
                .filter(|target| !strong.contains(target) && !demand.contains(target)),
        );
    }
    Ok(demand)
}

fn next_root(roots: &BTreeSet<u64>, root: u64) -> u64 {
    roots
        .range(root.saturating_add(1)..)
        .next()
        .copied()
        .unwrap_or(u64::MAX)
}

fn instructions(
    image: &ElfImage,
    data: &[u8],
    root: u64,
    end: u64,
    decoded: &BTreeMap<u64, usize>,
) -> Result<Vec<LiftInstruction>, Error> {
    decoded
        .iter()
        .filter(|(address, _)| root <= **address && **address < end)
        .map(|(&address, &size)| {
            let bytes = address::virtual_bytes(image, data, address, size as u64, "demand root")?;
            Ok(LiftInstruction {
                address,
                bytes: bytes.to_vec(),
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "tests/lift_demand.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/lift_demand_dump.rs"]
mod dump_tests;
