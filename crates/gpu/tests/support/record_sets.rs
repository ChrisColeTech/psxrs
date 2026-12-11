//! Two runs' blob as records (docs/waves/S1.md, D3): where only the order between waves
//! differs, a program's appends put the same records in other slots, so a blob that differs
//! is compared as a multiset of `stride`-byte records from its first byte (the bytes past the
//! last whole record compared as they are).

use std::collections::HashMap;

/// Whether `a` and `b` hold the same records of `stride` bytes, in any order.
pub fn same_records(a: &[u8], b: &[u8], stride: usize) -> bool {
    if a.len() != b.len() || stride == 0 {
        return false;
    }
    let whole = a.len() / stride * stride;
    if a[whole..] != b[whole..] {
        return false;
    }
    let mut counts: HashMap<&[u8], i64> = HashMap::new();
    for record in a[..whole].chunks(stride) {
        *counts.entry(record).or_default() += 1;
    }
    for record in b[..whole].chunks(stride) {
        *counts.entry(record).or_default() -= 1;
    }
    counts.values().all(|count| *count == 0)
}

/// The blobs of two runs that differ, each with whether its records are the same at `stride`.
pub fn blobs_as_sets(
    lanes: &[(u64, Vec<u8>)],
    waves: &[(u64, Vec<u8>)],
    stride: usize,
) -> Vec<(u64, bool)> {
    let pairs = lanes.iter().zip(waves);
    let differ = pairs.filter(|((_, a), (_, b))| a != b);
    differ
        .map(|((at, a), (_, b))| (*at, same_records(a, b, stride)))
        .collect()
}
