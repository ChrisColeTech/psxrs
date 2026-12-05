//! The AMM pool's range sets (`amm_pool.rs`): coalesced ranges (start to length), and the
//! backed pieces (guest address to length and physical start) that a release cuts.

use std::collections::BTreeMap;

/// Adds `[start, start + length)` to coalesced ranges.
pub(super) fn add(ranges: &mut BTreeMap<u64, u64>, start: u64, length: u64) {
    let (mut start, mut end) = (start, start + length);
    if let Some((&s, &l)) = ranges.range(..=start).next_back()
        && s + l >= start
    {
        (start, end) = (s, end.max(s + l));
        ranges.remove(&s);
    }
    while let Some((&s, &l)) = ranges.range(start..).next().filter(|(s, _)| **s <= end) {
        end = end.max(s + l);
        ranges.remove(&s);
    }
    ranges.insert(start, end - start);
}

/// Takes `[start, start + length)` out of coalesced ranges.
pub(super) fn remove(ranges: &mut BTreeMap<u64, u64>, start: u64, length: u64) {
    let end = start + length;
    let below = ranges.range(..start).next_back().map(|(&s, &l)| (s, l));
    let from = below
        .filter(|&(s, l)| s + l > start)
        .map_or(start, |(s, _)| s);
    let hit: Vec<(u64, u64)> = ranges.range(from..end).map(|(&s, &l)| (s, l)).collect();
    for (s, l) in hit {
        ranges.remove(&s);
        if s < start {
            ranges.insert(s, start - s);
        }
        if s + l > end {
            ranges.insert(end, s + l - end);
        }
    }
}

/// Takes `[start, start + length)` out of the backed pieces, keeping what lies outside it.
pub(super) fn cut(backed: &mut BTreeMap<u64, (u64, u64)>, start: u64, length: u64) {
    let end = start + length;
    let below = backed.range(..start).next_back().map(|(&s, &v)| (s, v));
    let from = below
        .filter(|&(s, (l, _))| s + l > start)
        .map_or(start, |(s, _)| s);
    let hit: Vec<(u64, (u64, u64))> = backed.range(from..end).map(|(&s, &v)| (s, v)).collect();
    for (s, (l, physical)) in hit {
        backed.remove(&s);
        if s < start {
            backed.insert(s, (start - s, physical));
        }
        if s + l > end {
            backed.insert(end, (s + l - end, physical + (end - s)));
        }
    }
}
