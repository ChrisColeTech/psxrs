//! Metadata-backed upper bounds for production function ownership.
//!
//! The unwind records and sized function symbols are indexed once per query set (`Extents`): a
//! title with hundreds of thousands of roots and records (a PS5 open-world eboot has some 300,000
//! of each) cannot afford a scan of every record per root.

use std::collections::{BTreeMap, BTreeSet};

use crate::constants::{SHN_UNDEF, STT_FUNC};
use crate::model::ElfImage;

/// The `[start, end)` ranges the metadata gives functions: FDEs and sized function symbols.
pub struct Extents {
    /// The greatest end among the ranges that begin at each start.
    exact: BTreeMap<u64, u64>,
    /// Every range, sorted by start, and the greatest end among the ranges up to each one.
    sorted: Vec<(u64, u64)>,
    reach: Vec<u64>,
}

impl Extents {
    pub fn new(image: &ElfImage) -> Self {
        let fdes = image
            .fdes
            .iter()
            .filter(|fde| fde.size > 0)
            .filter_map(|fde| fde.start.checked_add(fde.size).map(|end| (fde.start, end)));
        let symbols = image
            .dynamic
            .symbols
            .iter()
            .filter(|symbol| {
                symbol.size > 0 && symbol.kind == STT_FUNC && symbol.section != SHN_UNDEF
            })
            .filter_map(|symbol| {
                symbol
                    .value
                    .checked_add(symbol.size)
                    .map(|end| (symbol.value, end))
            });
        let mut sorted: Vec<(u64, u64)> = fdes.chain(symbols).collect();
        sorted.sort_unstable();
        let mut exact = BTreeMap::new();
        let mut reach = Vec::with_capacity(sorted.len());
        let mut furthest = 0;
        for &(start, end) in &sorted {
            let known = exact.entry(start).or_insert(end);
            *known = (*known).max(end);
            furthest = furthest.max(end);
            reach.push(furthest);
        }
        Self {
            exact,
            sorted,
            reach,
        }
    }

    /// The greatest end among the ranges that begin exactly at `root`.
    fn metadata_end(&self, root: u64) -> Option<u64> {
        self.exact.get(&root).copied()
    }

    /// The smallest end among the ranges that contain `address`.
    fn enclosing_end(&self, address: u64) -> Option<u64> {
        let mut index = self.sorted.partition_point(|(start, _)| *start <= address);
        let mut smallest = None;
        // Ranges before `index` begin at or below the address; stop once none of the ones
        // further back can reach past it.
        while index > 0 && self.reach[index - 1] > address {
            index -= 1;
            let end = self.sorted[index].1;
            if end > address {
                smallest = Some(smallest.map_or(end, |known: u64| known.min(end)));
            }
        }
        smallest
    }

    /// Where a demand function rooted at `root` must end: the end of the range enclosing it, or
    /// without one the next strong root (or its segment's end).
    pub fn demand_end(&self, image: &ElfImage, root: u64, strong: &BTreeSet<u64>) -> u64 {
        self.enclosing_end(root)
            .unwrap_or_else(|| next_end(image, strong, root))
    }
}

pub fn function_bounds(image: &ElfImage, roots: &BTreeSet<u64>) -> BTreeMap<u64, u64> {
    let extents = Extents::new(image);
    roots
        .iter()
        .map(|root| {
            let end = extents
                .metadata_end(*root)
                .unwrap_or_else(|| next_end(image, roots, *root));
            (*root, end)
        })
        .collect()
}

pub fn demand_end(image: &ElfImage, root: u64, strong: &BTreeSet<u64>) -> u64 {
    Extents::new(image).demand_end(image, root, strong)
}

fn next_end(image: &ElfImage, roots: &BTreeSet<u64>, root: u64) -> u64 {
    let segment_end = image.executable_segment(root).map_or(root, |segment| {
        segment.address.saturating_add(segment.file_size)
    });
    roots
        .range(root.saturating_add(1)..segment_end)
        .next()
        .copied()
        .unwrap_or(segment_end)
}

#[cfg(test)]
#[path = "tests/bounds.rs"]
mod tests;
