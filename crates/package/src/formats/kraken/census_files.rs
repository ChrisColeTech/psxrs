//! The per-file entropy-kind breakdown of a package census (docs/06 §1): each inner file
//! names the entropy-array kinds its blocks carry, so a real census can say which files hold
//! tANS, RLE or recursive arrays. A block contributes to every file it overlaps.

use crate::formats::kraken::census::EntropyCensus;
use crate::model::inner::InnerFile;
use crate::model::naps::UBlock;

/// One file's entropy-kind totals.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileCensus {
    pub path: String,
    pub entropy: EntropyCensus,
}

/// Assigns every block's census (in block order) to the files it overlaps. Output keeps the
/// input file order.
pub fn assign(files: &[InnerFile], blocks: &[UBlock], found: &[EntropyCensus]) -> Vec<FileCensus> {
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_key(|&index| files[index].logical);
    let mut totals = vec![EntropyCensus::default(); files.len()];
    let mut first = 0usize;
    for (block, census) in blocks.iter().zip(found) {
        let end = block.logical + u64::from(block.uncomp);
        while first < order.len()
            && files[order[first]].logical + files[order[first]].size <= block.logical
        {
            first += 1;
        }
        let mut at = first;
        while at < order.len() && files[order[at]].logical < end {
            let slot = order[at];
            for (total, count) in totals[slot].arrays.iter_mut().zip(census.arrays) {
                *total += count;
            }
            at += 1;
        }
    }
    (0..files.len())
        .map(|index| FileCensus {
            path: files[index].path.clone(),
            entropy: totals[index],
        })
        .collect()
}
