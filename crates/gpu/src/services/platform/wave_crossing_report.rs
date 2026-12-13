//! Emit successful milestones too: a fatal submission may terminate without destructors.
use super::{CROSSING_DETAILS, Stamp, Trace};

pub(super) struct Wait {
    at: u64,
    bytes: u64,
    write: bool,
    why: &'static str,
    ok: bool,
    after: Stamp,
}

impl Trace {
    pub fn host(
        &mut self,
        at: u64,
        bytes: u64,
        write: bool,
        why: &'static str,
        ok: bool,
        now: Stamp,
    ) {
        self.last_wait = Some(Wait {
            at,
            bytes,
            write,
            why,
            ok,
            after: now,
        });
        let c = &mut self.counts;
        c.waits += 1;
        let empty = bytes == 0 && !write;
        c.empty_reads += u64::from(empty);
        if c.waits.is_power_of_two() || (empty && c.empty_reads.is_power_of_two()) || !ok {
            self.report("host");
        }
    }

    pub fn retirement(&mut self, now: Stamp, ok: bool) {
        self.counts.failed += u64::from(!ok);
        let milestone = now.full != self.last.full && now.full.is_power_of_two();
        self.last = now;
        if milestone || !ok {
            self.report(if ok { "retired" } else { "error" });
        }
    }

    pub(super) fn report(&self, label: &str) {
        let c = &self.counts;
        eprintln!(
            "crossings: {label} run={} full={} {c:?}",
            self.last.run, self.last.full
        );
        if let Some(Wait {
            at,
            bytes,
            write,
            why,
            ok,
            after,
        }) = &self.last_wait
        {
            eprintln!(
                "crossings: last host {at:#x}+{bytes} write={write} why={why} ok={ok} {after:?}"
            );
        }
        if matches!(label, "error" | "end" | "retired") {
            for (low, entry) in self.live.iter().take(CROSSING_DETAILS as usize) {
                eprintln!("crossings: live {low:#x} {entry:?}");
            }
        }
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        self.report("end");
    }
}
