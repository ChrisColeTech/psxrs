//! One draw's looks at once (docs/11 S7c-1; sharing a report within a draw is allowed by
//! docs/09 §6.2, never across draws or CPU-visible points): looks whose pages lie at most
//! `WATCH_MERGE_GAP_PAGES` apart share one report over the union of their pages, made and
//! recorded under the tracker's lock as a single look's is. The pages in the gaps are reported
//! and recorded too, so a write there is listed for every later look that covers it: nothing a
//! single look would have seen is lost, and each look is answered for its own pages only.

use std::sync::PoisonError;

use os::watch::{Stamp, Watched};

use super::{Tracker, pages_of, same_layout};
use crate::constants::guest::{WATCH_MERGE_GAP_PAGES, WATCH_PAGE};
use crate::services::platform::ProcessMemory;

/// A look: guest address, length, and the stamp it compares with.
pub(crate) type Look = (u64, u64, Option<Stamp>);

/// Groups of look indexes, by first page, whose pages are at most `gap` pages apart, with the
/// pages each group's report covers.
pub(super) fn groups(
    pages: &[Option<std::ops::RangeInclusive<u64>>],
    gap: u64,
) -> Vec<(std::ops::RangeInclusive<u64>, Vec<usize>)> {
    let mut order: Vec<usize> = (0..pages.len()).filter(|i| pages[*i].is_some()).collect();
    order.sort_by_key(|i| pages[*i].as_ref().map(|p| *p.start()));
    let mut groups: Vec<(std::ops::RangeInclusive<u64>, Vec<usize>)> = Vec::new();
    for index in order {
        let Some(range) = pages[index].clone() else {
            continue;
        };
        match groups.last_mut() {
            Some((union, members)) if *range.start() <= union.end().saturating_add(gap + 1) => {
                *union = *union.start()..=(*union.end()).max(*range.end());
                members.push(index);
            }
            _ => groups.push((range, vec![index])),
        }
    }
    groups
}

impl Tracker {
    /// Answers each of `looks` as `watch` would, with one report per group of nearby looks.
    pub(super) fn report_many(
        &self,
        memory: &ProcessMemory,
        base: u64,
        looks: &[Look],
    ) -> Vec<Watched> {
        let mut answers = vec![Watched::unknown(); looks.len()];
        if self.off.load(std::sync::atomic::Ordering::Relaxed) {
            return answers;
        }
        let pages: Vec<_> = looks.iter().map(|(a, l, _)| pages_of(*a, *l)).collect();
        let before = self.layout();
        let mut recorded = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let groups = groups(&pages, WATCH_MERGE_GAP_PAGES);
        if super::gaps::on() {
            let size = |pages: &std::ops::RangeInclusive<u64>| pages.end() - pages.start() + 1;
            let own = pages.iter().flatten().map(size).sum();
            let queried = groups.iter().map(|(union, _)| size(union)).sum();
            super::gaps::batch(looks.len() as u64, own, queried);
        }
        for (union, members) in groups {
            if base.checked_add(union.end() * WATCH_PAGE).is_none() {
                continue;
            }
            let size = (union.end() - union.start() + 1) * WATCH_PAGE;
            let report = recorded.report(base, size as usize, |written| {
                self.query(memory, base, union.clone(), written)
            });
            let Ok(epoch) = report else {
                self.off.store(true, std::sync::atomic::Ordering::Relaxed);
                return vec![Watched::unknown(); looks.len()];
            };
            let after = self.layout();
            for index in members {
                let Some(own) = pages[index].clone() else {
                    continue;
                };
                let since = looks[index]
                    .2
                    .filter(|since| same_layout(since.layout, after));
                let unchanged =
                    since.is_some_and(|since| recorded.unchanged(own.clone(), since.epoch));
                if let Some(since) = since.filter(|_| !unchanged) {
                    super::share::note(&recorded, &own, since.epoch);
                }
                let stamp = Stamp {
                    epoch,
                    layout: before,
                };
                answers[index] = Watched {
                    stamp: Some(stamp),
                    unchanged,
                };
            }
        }
        answers
    }
}
