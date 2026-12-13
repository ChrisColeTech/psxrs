//! PSXRS_DIAG_LOOKS=1. Same outer time as the frame counter. No shared worker lock
//! or additional per-call clock for unsampled looks. Charge by completion time.
use os::watch::looks::{self, PARTS, Sample};
use std::cell::RefCell;
use std::fmt::Write;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const NAMES: [&str; 9] = [
    "program", "texture", "lone", "b1", "b2-4", "b5-8", "b9-16", "b17-32", "b33+",
];

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Program,
    Texture,
    Lone,
    Batch(usize),
}

impl Kind {
    fn index(self) -> usize {
        match self {
            Self::Program => 0,
            Self::Texture => 1,
            Self::Lone => 2,
            Self::Batch(0..=1) => 3,
            Self::Batch(2..=4) => 4,
            Self::Batch(5..=8) => 5,
            Self::Batch(9..=16) => 6,
            Self::Batch(17..=32) => 7,
            Self::Batch(_) => 8,
        }
    }
}

#[derive(Default)]
struct Row {
    calls: u64,
    members: u64,
    ns: u64,
    samples: u64,
    sampled_ns: u64,
    calls_by_part: [u64; PARTS],
    ns_by_part: [u64; PARTS],
}

impl Row {
    fn add(&mut self, kind: Kind, ns: u64, sample: Option<Sample>) {
        self.calls += 1;
        self.members += if let Kind::Batch(n) = kind {
            n as u64
        } else {
            1
        };
        self.ns += ns;
        if let Some(s) = sample {
            self.samples += 1;
            self.sampled_ns += ns;
            for i in 0..PARTS {
                self.calls_by_part[i] += s.calls[i];
                self.ns_by_part[i] += s.ns[i];
            }
        }
    }
}

struct Buckets {
    anchor: Instant,
    unix: u128,
    start: u128,
    worker: String,
    seed: u64,
    rows: [Row; NAMES.len()],
}

impl Buckets {
    fn new() -> Self {
        let anchor = Instant::now();
        let unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let thread = std::thread::current();
        Self {
            anchor,
            unix,
            start: 0,
            worker: thread.name().unwrap_or("unnamed").replace(' ', "_"),
            seed: unix as u64 | 1,
            rows: Default::default(),
        }
    }

    fn sample(&mut self) -> bool {
        // Avoid synchronizing with periodic draw layouts.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed & 63 == 0
    }

    fn flush(&mut self) {
        if self.start == 0 {
            return;
        }
        let mut line = format!("diag looks ns {} {}", self.start, self.worker);
        for (name, row) in NAMES.iter().zip(&mut self.rows) {
            if row.calls == 0 {
                continue;
            }
            let r = std::mem::take(row);
            let _ = write!(
                line,
                "|{name} {} {} {} {} {}",
                r.calls, r.members, r.ns, r.samples, r.sampled_ns
            );
            for n in r.calls_by_part.into_iter().chain(r.ns_by_part) {
                let _ = write!(line, " {n}");
            }
        }
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr().lock(), "{line}");
    }
}

impl Drop for Buckets {
    fn drop(&mut self) {
        self.flush();
    }
}

thread_local! {
    static LOCAL: RefCell<Buckets> = RefCell::new(Buckets::new());
}

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("PSXRS_DIAG_LOOKS").is_ok_and(|v| v == "1"))
}

pub(super) fn begin() -> bool {
    let sample = LOCAL.with_borrow_mut(Buckets::sample);
    if sample {
        looks::begin();
    }
    sample
}

pub(super) fn finish(kind: Kind, sampled: bool, end: Instant, ns: u64) {
    let parts = sampled.then(looks::end);
    LOCAL.with_borrow_mut(|b| {
        let ms = (b.unix + end.duration_since(b.anchor).as_nanos()) / 1_000_000;
        let start = ms - ms % 250;
        if b.start != start {
            b.flush();
            b.start = start;
        }
        b.rows[kind.index()].add(kind, ns, parts);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_outer_look_enters_the_worker_bucket_when_enabled() {
        if !enabled() {
            return;
        }
        let calls = || LOCAL.with_borrow(|b| b.rows.iter().map(|r| r.calls).sum::<u64>());
        assert_eq!(calls(), 0);
        super::super::batch(12, || {
            super::super::spent(super::super::Span::ProgramLooks, || ());
        });
        assert_eq!(calls(), 1);
        LOCAL.with_borrow(|b| assert_eq!(b.rows[6].members, 12));
    }

    #[test]
    fn sizes_and_unsampled_totals_stay_distinct() {
        let mut b = Buckets::new();
        for n in [1, 2, 4, 5, 8, 9, 16, 17, 32, 33] {
            let k = Kind::Batch(n);
            b.rows[k.index()].add(k, 7, (n == 16).then(Sample::default));
        }
        let r = &b.rows[6];
        assert_eq!(
            (r.calls, r.members, r.ns, r.samples, r.sampled_ns),
            (2, 25, 14, 1, 7)
        );
    }
}
