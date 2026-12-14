//! One input stream, two recency policies. Only the real source owns bytes,
//! performs validation and calls the loader. No sequence is retained.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::{Kind, Reason, Row, SOURCE_BUCKETS, SOURCE_RECENT, Store, Trace, unix_ns};
use crate::constants::prepare::{DRAW_SHADOW_ENV, SOURCE_MISS_ENV};

#[path = "draw_replay_report.rs"]
mod report;

#[derive(Default, PartialEq)]
struct Counts {
    attempts: u64,
    changed: u64,
    read_failed: u64,
    failed: u64,
    bytes: u64,
    replaced: u64,
    evicted: u64,
}

impl Counts {
    fn from_rows(rows: &[Row]) -> Self {
        let mut sum = Self::default();
        for r in rows {
            sum.attempts += r.absent + r.changed + r.read_failed;
            sum.changed += r.changed;
            sum.read_failed += r.read_failed;
            sum.failed += r.make_failed;
            sum.bytes += r.bytes;
            sum.replaced += r.replaced;
            sum.evicted += r.evictions;
        }
        sum
    }
}

pub(super) struct Replay {
    shadow: Store<()>,
    primary: &'static str,
    limit: usize,
    lookups: u64,
    present: u64,
    shadow_present: u64,
    found: bool,
    actual: Counts,
    shadow_replaced: u64,
    shadow_evicted: u64,
    paired_bytes: u64,
    presence_errors: u64,
    action_errors: u64,
    victim_errors: u64,
}

impl Trace {
    pub(in crate::services::renderer::sources) fn configured(
        kind: Kind,
        limit: usize,
        indexed: bool,
    ) -> Option<Box<Self>> {
        let mut trace = Self::selected(kind, std::env::var(SOURCE_MISS_ENV).ok().as_deref())?;
        let setting = std::env::var(DRAW_SHADOW_ENV).ok();
        trace.enable_replay(limit, indexed, setting.as_deref());
        Some(trace)
    }

    pub(crate) fn selected(kind: Kind, setting: Option<&str>) -> Option<Box<Self>> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        (setting == Some("1")).then(|| {
            Box::new(Self {
                closed: None,
                kind,
                id: NEXT.fetch_add(1, Ordering::Relaxed),
                origin: Instant::now(),
                unix_ns: unix_ns(),
                rows: Vec::with_capacity(SOURCE_BUCKETS),
                recent: VecDeque::with_capacity(SOURCE_RECENT),
                dropped: 0,
                replay: None,
            })
        })
    }

    pub(in crate::services::renderer) fn enable_replay(
        &mut self,
        limit: usize,
        indexed: bool,
        setting: Option<&str>,
    ) {
        if matches!(self.kind, Kind::Draw) && setting == Some("1") {
            self.replay = Some(Box::new(Replay {
                shadow: Store::select(limit, &Kind::Draw, (!indexed).then_some("1")),
                primary: if indexed { "indexed" } else { "scan" },
                limit,
                lookups: 0,
                present: 0,
                shadow_present: 0,
                found: false,
                actual: Counts::default(),
                shadow_replaced: 0,
                shadow_evicted: 0,
                paired_bytes: 0,
                presence_errors: 0,
                action_errors: 0,
                victim_errors: 0,
            }));
        }
    }

    #[inline]
    pub(in crate::services::renderer::sources) fn lookup(&mut self, key: u64, present: bool) {
        if let Some(r) = &mut self.replay {
            // Both gets refresh before validation, even on a failed remake.
            r.found = r.shadow.get(&key).is_some();
            r.lookups += 1;
            r.present += u64::from(present);
            r.shadow_present += u64::from(r.found);
            r.presence_errors += u64::from(present != r.found);
        }
    }
}

impl Replay {
    pub(super) fn made(
        &mut self,
        key: u64,
        reason: Reason,
        success: bool,
        bytes: u64,
        victim: Option<u64>,
    ) {
        let present = reason != Reason::Absent;
        self.actual.attempts += 1;
        self.actual.changed += u64::from(reason == Reason::Changed);
        self.actual.read_failed += u64::from(reason == Reason::ReadFailed);
        self.actual.bytes += bytes;
        if self.found == present {
            self.paired_bytes += bytes;
        }
        if !success {
            self.actual.failed += 1;
            return;
        }
        self.actual.replaced += u64::from(present);
        self.shadow_replaced += u64::from(self.found);
        self.action_errors += u64::from(self.found != present);
        let mut other = None;
        self.shadow
            .add_observed(key, (), Some(&mut |k, _| other = Some(*k)));
        self.actual.evicted += u64::from(victim.is_some());
        self.shadow_evicted += u64::from(other.is_some());
        self.victim_errors += u64::from(victim != other);
    }
}

#[cfg(test)]
#[path = "tests/draw_replay_source.rs"]
mod tests;
