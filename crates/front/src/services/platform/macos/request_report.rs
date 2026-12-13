//! Bounded diagnostics: never wait on a logger, host or queue lock to sample
//! the pump. A slow sink can lose records, not delay the socket response.

use super::{Kind, PHASES, STRIDE, Trace};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(super) struct Budget {
    captures: AtomicUsize,
    quits: AtomicUsize,
    faults: AtomicUsize,
}

impl Budget {
    fn admit(&self, kind: Kind, event: &str) -> bool {
        let (used, limit) = match (kind, event) {
            (Kind::Quit, _) => (&self.quits, 64),
            (_, "timeout" | "disconnected" | "closed" | "write_failed" | "receiver_gone") => {
                (&self.faults, 128)
            }
            (Kind::Capture, _) => (&self.captures, 2048),
            _ => return false,
        };
        used.try_update(Relaxed, Relaxed, |n| (n < limit).then_some(n + 1))
            .is_ok()
    }
}

#[derive(Debug)]
pub(in crate::services::platform::pipe) struct Report {
    pub id: u64,
    pub kind: Kind,
    pub event: &'static str,
    pub at: u64,
    pub tick: u64,
    pub last: u64,
    pub phase: &'static str,
}

impl Trace {
    pub(in crate::services::platform::pipe) fn note(
        &self,
        id: u64,
        kind: Kind,
        event: &'static str,
    ) {
        if !self.budget.admit(kind, event) {
            return;
        }
        let current = self.current.load(Relaxed);
        let report = Report {
            id,
            kind,
            event,
            tick: self.tick.load(Relaxed),
            at: self.now(),
            last: current / STRIDE,
            phase: PHASES[(current % STRIDE) as usize],
        };
        let _ = self.reports.try_send(report);
    }
}

pub(super) fn listen(reports: Receiver<Report>) {
    let _ = std::thread::Builder::new()
        .name("Mac capture diagnostics".into())
        .spawn(move || {
            for r in reports {
                let _ = writeln!(
                    std::io::stderr().lock(),
                    "mac-ctl us={} id={} {:?} {} dequeued={} last={} phase={} tick_us={}",
                    r.at,
                    r.id,
                    r.kind,
                    r.event,
                    r.id != 0 && r.id <= r.last,
                    r.last,
                    r.phase,
                    r.tick
                );
            }
        });
}
