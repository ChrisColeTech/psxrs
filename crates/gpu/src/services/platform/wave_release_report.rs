//! Follow-up observations are charged to the initiating retirement's quarter second,
//! even when the next ReleaseMem is in a later bucket. No per-packet output.

use super::{Class, Release, next::Path};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Keep raw header, both controls, upper address bits and every trailing word.
/// Don't group by changing low immediates or destination. Include unused low data.
pub(crate) fn coverage(header: u32, body: &[u32], rights: super::Name) {
    let &[event, control, low, high, data, ref tail @ ..] = body else {
        return;
    };
    let mut raw = format!("{header:08x}/{event:08x}/{control:08x}/{high:08x}");
    if matches!(control >> 29, 0 | 3 | 4) {
        let _ = write!(raw, "/{data:08x}");
    }
    for word in tail {
        let _ = write!(raw, "/{word:08x}");
    }
    super::TRACE.with_borrow_mut(|trace| {
        if let Some(r) = &mut trace.current {
            r.class.controls = raw;
            r.class.rights = rights;
        }
        if let Some(last) = &mut trace.previous {
            last.class.following =
                if !matches!(body, [0x62f, 0x2300_0000, _, _, _, 0]) || high > 0xff || low & 3 != 0
                {
                    "other"
                } else {
                    rights
                };
        }
    });
}

#[derive(Default)]
pub(super) struct Buckets {
    start: u128,
    totals: BTreeMap<(Class, Path), Totals>,
}

#[derive(Default)]
struct Totals {
    releases: u64,
    retirements: u64,
    waits: u64,
    ns: u128,
    packets: u64,
    work: u64,
}

impl Buckets {
    pub(super) fn add(&mut self, r: Release) {
        let start = r.ms - r.ms % 250;
        if start != self.start {
            self.flush();
            self.start = start;
        }
        let t = self.totals.entry((r.class, r.next.path)).or_default();
        t.releases += 1;
        t.retirements += r.calls;
        t.waits += r.waits;
        t.ns += r.waited.as_nanos();
        t.packets += r.next.packets;
        t.work += r.next.work;
    }

    pub(super) fn line(&self) -> String {
        let mut line = format!("diag release ns {}", self.start);
        for ((c, path), t) in &self.totals {
            let _ = write!(
                line,
                "|{} {} {} {} {} {} {} {} {};{};{}",
                c.select,
                c.interrupt,
                c.bytes,
                c.residue,
                c.import,
                c.deferred,
                c.origin,
                u8::from(c.follows),
                u8::from(c.queued),
                c.cause,
                c.detail
            );
            for field in path.fields() {
                let _ = write!(line, ";{}", if field.is_empty() { "-" } else { field });
            }
            let _ = write!(
                line,
                ";{} {} {} {}",
                c.controls,
                c.rights,
                u8::from(c.waited),
                c.following
            );
            let _ = write!(
                line,
                ";{} {} {} {} {} {}",
                t.releases, t.retirements, t.waits, t.ns, t.packets, t.work
            );
        }
        line
    }

    fn flush(&mut self) {
        if !self.totals.is_empty() {
            use std::io::Write as _;
            let _ = writeln!(std::io::stderr().lock(), "{}", self.line());
            self.totals.clear();
        }
    }
}

impl Drop for Buckets {
    fn drop(&mut self) {
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn delayed_observations_charge_original_bucket_and_keep_interrupt_three_separate() {
        let mut buckets = Buckets::default();
        for interrupt in [0, 3, 3] {
            let mut r = Release::new(1 << 29 | interrupt << 24, 4, 4, "apart");
            r.ms = 749;
            r.calls = 1;
            r.waits = 3;
            r.waited = Duration::from_nanos(42);
            buckets.add(r);
        }
        let line = buckets.line();
        assert!(line.starts_with("diag release ns 500|1 0 4 4"));
        assert!(line.contains(";1 1 3 42 0 0|1 3 4 4"));
        assert!(line.ends_with(";2 2 6 84 0 0"));
        buckets.totals.clear();
    }
}
