//! Metadata-backed upper bounds for production function ownership.

use std::collections::{BTreeMap, BTreeSet};

use crate::constants::{SHN_UNDEF, STT_FUNC};
use crate::model::ElfImage;

pub fn function_bounds(image: &ElfImage, roots: &BTreeSet<u64>) -> BTreeMap<u64, u64> {
    roots
        .iter()
        .map(|root| {
            let end = metadata_end(image, *root).unwrap_or_else(|| next_end(image, roots, *root));
            (*root, end)
        })
        .collect()
}

pub fn demand_end(image: &ElfImage, root: u64, strong: &BTreeSet<u64>) -> u64 {
    let enclosing_fde = image
        .fdes
        .iter()
        .filter_map(|fde| fde.start.checked_add(fde.size).map(|end| (fde.start, end)))
        .filter(|(start, end)| *start <= root && root < *end)
        .map(|(_, end)| end)
        .min();
    let enclosing_symbol = image
        .dynamic
        .symbols
        .iter()
        .filter(|symbol| symbol.size > 0 && symbol.kind == STT_FUNC && symbol.section != SHN_UNDEF)
        .filter_map(|symbol| {
            symbol
                .value
                .checked_add(symbol.size)
                .map(|end| (symbol.value, end))
        })
        .filter(|(start, end)| *start <= root && root < *end)
        .map(|(_, end)| end)
        .min();
    enclosing_fde
        .into_iter()
        .chain(enclosing_symbol)
        .min()
        .unwrap_or_else(|| next_end(image, strong, root))
}

fn metadata_end(image: &ElfImage, root: u64) -> Option<u64> {
    let fde = image
        .fdes
        .iter()
        .filter(|fde| fde.start == root && fde.size > 0)
        .filter_map(|fde| root.checked_add(fde.size))
        .max();
    let symbol = image
        .dynamic
        .symbols
        .iter()
        .filter(|symbol| {
            symbol.value == root
                && symbol.size > 0
                && symbol.kind == STT_FUNC
                && symbol.section != SHN_UNDEF
        })
        .filter_map(|symbol| root.checked_add(symbol.size))
        .max();
    match (fde, symbol) {
        (Some(left), Some(right)) => Some(left.max(right)),
        (value @ Some(_), None) | (None, value @ Some(_)) => value,
        (None, None) => None,
    }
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
