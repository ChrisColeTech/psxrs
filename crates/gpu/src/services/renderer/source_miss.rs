//! Miss-only diagnostics. Each map owns its clock, recent victims and sparse buckets.
//! No clocks on hits, guest data in the report or logging while rebuilding a source.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{Error, GuestAccess, Kept, Source, rebuild};
use crate::constants::prepare::{SOURCE_BUCKET_MS, SOURCE_BUCKETS, SOURCE_MISS_ENV, SOURCE_RECENT};

#[derive(Debug)]
pub(in crate::services::renderer) enum Kind {
    Draw,
    Fetch,
    Compute,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Reason {
    Absent,
    Changed,
    ReadFailed,
}

#[derive(Default)]
struct Row {
    bucket: u128,
    first: Duration,
    last: Duration,
    absent: u64,
    changed: u64,
    read_failed: u64,
    make_failed: u64,
    bytes: u64,
    replaced: u64,
    evictions: u64,
    quick: u64,
    expired: u64,
    make: Duration,
    insert: Duration,
    search: Duration,
}

pub(in crate::services::renderer) struct Trace {
    pub(in crate::services::renderer) closed: Option<Arc<AtomicBool>>,
    kind: Kind,
    id: u64,
    origin: Instant,
    unix_ns: u128,
    rows: Vec<Row>,
    recent: VecDeque<u64>,
    dropped: u64,
}

fn unix_ns() -> u128 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |time| time.as_nanos())
}

impl Trace {
    pub(super) fn configured(kind: Kind) -> Option<Box<Self>> {
        Self::selected(kind, std::env::var(SOURCE_MISS_ENV).ok().as_deref())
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
            })
        })
    }

    /// Assign the entire miss to its completion bucket, retaining its outer edges.
    fn row(&mut self, first: Duration, last: Duration) -> Option<&mut Row> {
        let bucket = last.as_millis() / u128::from(SOURCE_BUCKET_MS);
        if self.rows.last().is_none_or(|row| row.bucket != bucket) {
            if self.rows.len() >= SOURCE_BUCKETS {
                self.dropped += 1;
                return None;
            }
            self.rows.push(Row {
                bucket,
                first,
                ..Row::default()
            });
        }
        let row = self.rows.last_mut()?;
        row.last = last;
        Some(row)
    }

    pub(super) fn rebuild<T>(
        &mut self,
        kept: &mut Kept<u64, Source<T>>,
        address: u64,
        reason: Reason,
        memory: &dyn GuestAccess,
        make: impl FnOnce(&dyn GuestAccess) -> Result<T, Error>,
    ) -> Result<Arc<Source<T>>, Error> {
        let start = Instant::now();
        let (made, bytes) = rebuild::<true, T>(memory, make);
        let built = Instant::now();
        let mut victim = None;
        let result = made.map(|source| {
            let mut report = |key: &u64, time| victim = Some((*key, time));
            kept.add_observed(address, source, Some(&mut report))
        });
        let end = Instant::now();
        let inserted = result.is_ok();
        // Check before recording this insertion's eviction, even at capacity zero.
        let quick = inserted && reason == Reason::Absent && self.recent.contains(&address);
        let expired = victim.is_some() && self.recent.len() == SOURCE_RECENT;
        if let Some((key, _)) = victim {
            if expired {
                self.recent.pop_front();
            }
            self.recent.push_back(key);
        }
        if let Some(row) = self.row(start - self.origin, end - self.origin) {
            match reason {
                Reason::Absent => row.absent += 1,
                Reason::Changed => row.changed += 1,
                Reason::ReadFailed => row.read_failed += 1,
            }
            row.make_failed += u64::from(!inserted);
            row.bytes += bytes;
            row.make += built - start;
            if inserted {
                row.insert += end - built;
                row.replaced += u64::from(reason != Reason::Absent);
            }
            if let Some((_, search)) = victim {
                row.evictions += 1;
                row.search += search;
            }
            row.quick += u64::from(quick);
            row.expired += u64::from(expired);
        }
        result
    }

    pub(in crate::services::renderer) fn write_to(
        &self,
        out: &mut impl Write,
        finish: (Instant, u128),
    ) -> io::Result<()> {
        let (elapsed, end) = ((finish.0 - self.origin).as_nanos(), finish.1);
        let (id, kind) = (self.id, &self.kind);
        writeln!(
            out,
            "source-miss begin map={id} kind={kind:?} unix_ns={} bucket_ms={SOURCE_BUCKET_MS} \
             recent={SOURCE_RECENT} capacity={SOURCE_BUCKETS}",
            self.unix_ns
        )?;
        for (seq, r) in self.rows.iter().enumerate() {
            let (absent, changed, read_failed) = (r.absent, r.changed, r.read_failed);
            let (make_failed, bytes, replaced) = (r.make_failed, r.bytes, r.replaced);
            let (evictions, quick, expired) = (r.evictions, r.quick, r.expired);
            writeln!(
                out,
                "source-miss row map={id} seq={seq} bucket={} first_ns={} last_ns={} \
                 absent={absent} changed={changed} read_failed={read_failed} \
                 make_failed={make_failed} bytes={bytes} replaced={replaced} \
                 evictions={evictions} quick={quick} expired={expired} \
                 make_ns={} insert_ns={} search_ns={}",
                r.bucket,
                r.first.as_nanos(),
                r.last.as_nanos(),
                r.make.as_nanos(),
                r.insert.as_nanos(),
                r.search.as_nanos()
            )?;
        }
        writeln!(
            out,
            "source-miss end map={id} rows={} dropped={} elapsed_ns={elapsed} unix_ns={end}",
            self.rows.len(),
            self.dropped
        )
    }

    pub(in crate::services::renderer) fn finish_time() -> (Instant, u128) {
        (Instant::now(), unix_ns())
    }
}

#[cfg(test)]
#[path = "tests/source_miss.rs"]
mod tests;
