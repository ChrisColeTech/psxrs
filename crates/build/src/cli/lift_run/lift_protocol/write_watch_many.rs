//! One draw's looks at once (docs/11 S7c-1; sharing a report within a draw is allowed by
//! docs/09 §6.2, never across draws or CPU-visible points): looks whose pages lie at most
//! `WATCH_MERGE_GAP_PAGES` apart share one report over the union of their pages, made and
//! recorded under the tracker's lock as a single look's is. The pages in the gaps are reported
//! and recorded too, so a write there is listed for every later look that covers it: nothing a
//! single look would have seen is lost, and each look is answered for its own pages only.

use std::ops::{Range, RangeInclusive};

use os::watch::{Stamp, Watched};

use super::{Tracker, pages_of, same_layout};
use crate::constants::guest::{WATCH_MERGE_GAP_PAGES, WATCH_PAGE};
use crate::services::platform::ProcessMemory;

/// A look: guest address, length, and the stamp it compares with.
pub(crate) type Look = (u64, u64, Option<Stamp>);

pub(super) struct Member {
    pub(super) index: usize,
    first: u64,
    last: u64,
}

/// Each union owns a contiguous span of the same sorted list. Equal starts retain
/// input order; even identical ranges can have different stamps.
pub(super) struct Batch {
    pub(super) members: Vec<Member>,
    pub(super) unions: Vec<(RangeInclusive<u64>, Range<usize>)>,
}

pub(super) fn members(looks: &[Look]) -> Vec<Member> {
    let mut members = Vec::with_capacity(looks.len());
    for (index, &(address, length, _)) in looks.iter().enumerate() {
        if let Some(pages) = pages_of(address, length) {
            let (first, last) = pages.into_inner();
            members.push(Member { index, first, last });
        }
    }
    members
}

pub(super) fn groups(mut members: Vec<Member>, gap: u64) -> Batch {
    members.sort_by_key(|m| m.first);
    let distance = gap.saturating_add(1);
    let mut batch = Batch {
        unions: Vec::with_capacity(members.len()),
        members,
    };
    for (i, m) in batch.members.iter().enumerate() {
        match batch.unions.last_mut() {
            Some((union, span)) if m.first <= union.end().saturating_add(distance) => {
                *union = *union.start()..=(*union.end()).max(m.last);
                span.end = i + 1;
            }
            _ => batch.unions.push((m.first..=m.last, i..i + 1)),
        }
    }
    batch
}

impl Tracker {
    /// Answers each of `looks` as `watch` would, with one report per group of nearby looks.
    pub(crate) fn watch_many(
        &self,
        memory: &ProcessMemory,
        base: u64,
        looks: &[Look],
    ) -> Vec<Watched> {
        let mut answers = vec![Watched::unknown(); looks.len()];
        if self.off.load(std::sync::atomic::Ordering::Relaxed) {
            return answers;
        }
        // Only input arithmetic moves out of the critical section. A destructive
        // query and its recording still run under the same lock for the whole draw.
        let (before, batch) = os::watch::looks::time(os::watch::looks::Part::Group, || {
            let valid = members(looks);
            (self.layout(), groups(valid, WATCH_MERGE_GAP_PAGES))
        });
        if super::gaps::on() {
            let own = batch.members.iter().map(|m| m.last - m.first + 1).sum();
            let queried = batch
                .unions
                .iter()
                .map(|(u, _)| u.end() - u.start() + 1)
                .sum();
            super::gaps::batch(looks.len() as u64, own, queried);
        }
        let mut recorded = os::watch::looks::lock(&self.pages);
        // Another caller may have disabled tracking while we sorted or waited.
        if self.off.load(std::sync::atomic::Ordering::Relaxed) {
            return answers;
        }
        for (union, span) in &batch.unions {
            if base.checked_add(union.end() * WATCH_PAGE).is_none() {
                continue;
            }
            let size = (union.end() - union.start() + 1) * WATCH_PAGE;
            let report = recorded.report(base, size as usize, |state, written| {
                self.query(state, memory, base, union.clone(), written)
            });
            let Ok(epoch) = report else {
                self.off.store(true, std::sync::atomic::Ordering::Relaxed);
                return vec![Watched::unknown(); looks.len()];
            };
            let after = self.layout();
            for member in &batch.members[span.clone()] {
                let index = member.index;
                let own = member.first..=member.last;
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
