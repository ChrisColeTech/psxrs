//! What a bindless table of T#s holds, for the refusal of one past the limit
//! (`resource_built.rs`): how many T#s aren't zeros, how many of those differ, how many
//! surfaces they show and those surfaces' memory: what binding the ones in use would make.

use std::collections::{HashMap, HashSet};

use super::dispatch_images::image_memory;

/// The table's T#s, 32 bytes each, counted.
pub(super) fn counted(bytes: &[u8]) -> String {
    let used = bytes
        .as_chunks::<32>()
        .0
        .iter()
        .filter(|it| **it != [0; 32]);
    let distinct: HashSet<&[u8; 32]> = used.clone().collect();
    // Each surface by its address, with the most bytes any T# of it covers.
    let mut surfaces: HashMap<u64, u64> = HashMap::new();
    let mut unknown = 0;
    for entry in &distinct {
        let words: [u32; 8] = std::array::from_fn(|index| {
            let at = index * 4;
            u32::from_le_bytes([entry[at], entry[at + 1], entry[at + 2], entry[at + 3]])
        });
        match image_memory(words) {
            Ok((texture, bytes, _)) => {
                let held = surfaces.entry(texture.address).or_default();
                *held = (*held).max(bytes);
            }
            Err(_) => unknown += 1,
        }
    }
    let total: u64 = surfaces.values().sum();
    let mib = total as f64 / f64::from(1 << 20);
    format!(
        "{} not zeros, {} different, {} surfaces of {mib:.1} MiB, {unknown} not sized",
        used.count(),
        distinct.len(),
        surfaces.len()
    )
}
