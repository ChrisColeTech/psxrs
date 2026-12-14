//! Observations below Before.device and Resolve.sent. Only the caller writes
//! packet totals; the worker publishes two timestamps on the send's own proof.

pub(crate) mod drain;
mod fields;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use super::Row;
use super::scopes::active;
use fields::Fields;

static ON: AtomicBool = AtomicBool::new(false);

pub(super) fn configure(dispatch: bool) {
    let on = dispatch && std::env::var("PSXRS_DIAG_RECORDER_COST").as_deref() == Ok("1");
    ON.store(on, Ordering::Relaxed);
}

pub(crate) fn enabled() -> bool {
    ON.load(Ordering::Relaxed) && super::enabled()
}

/// Single writer per cell. A proof can be cloned or queried many times.
#[derive(Default)]
pub(crate) struct Trace {
    pub ticket: OnceLock<Option<u64>>,
    pub start: OnceLock<Instant>,
    pub published: OnceLock<Instant>,
    pub poison: AtomicBool,
    queried: AtomicBool,
}

#[derive(Debug, Default)]
pub(super) struct Costs {
    device: Fields,
    sent: Fields,
    in_proof: bool,
}

pub(super) fn append(row: &Row, name: &str, lines: &mut Vec<String>) {
    if enabled() {
        let empty = Costs::default();
        let costs = row.recorder.as_deref().unwrap_or(&empty);
        lines.push(costs.device.line("device", name));
        lines.push(costs.sent.line("sent", name));
    }
}

fn observe<T>(work: impl FnOnce(&mut Costs, u128) -> T) -> Option<T> {
    if !enabled() {
        return None;
    }
    active(|call, base| work(call.row.recorder.get_or_insert_with(Box::default), base))
}

pub(super) fn begin() -> Option<u128> {
    observe(|costs, _| {
        costs.in_proof = true;
        costs.sent.calls
    })
}

pub(super) fn end(base: u128) {
    observe(|costs, _| {
        costs.in_proof = false;
        costs.sent.no_recorder += u128::from(costs.sent.calls == base);
    });
}

pub(crate) fn proof(done: &crate::services::completion::Done) -> Result<(), crate::model::Error> {
    if enabled() && done.is_composed() {
        observe(|costs, _| costs.sent.composed += u128::from(costs.in_proof));
    }
    done.sent()
}

#[cfg(test)]
pub(crate) fn mode() -> impl Drop {
    let guard = super::tests::mode(true);
    ON.store(true, Ordering::Relaxed);
    guard
}

/// Start only on the explicit LiveRead device acquisition, or a recorder
/// child reached inside resolve::sent (possibly via Both or another owner).
pub(crate) struct Probe<'a> {
    trace: Option<&'a Trace>,
    sent: bool,
    mark: Option<(Instant, u128)>,
}

impl<'a> Probe<'a> {
    pub(crate) fn off() -> Self {
        Self {
            trace: None,
            sent: false,
            mark: None,
        }
    }

    pub(crate) fn new(trace: &'a Option<Arc<Trace>>, sent: bool) -> Self {
        let trace = trace.as_deref();
        let mark = observe(|costs, base| {
            if sent && !costs.in_proof {
                return None;
            }
            let row = if sent {
                &mut costs.sent
            } else {
                &mut costs.device
            };
            row.calls += 1;
            if let Some(trace) = trace {
                if sent {
                    row.repeated += u128::from(trace.queried.swap(true, Ordering::Relaxed));
                }
                row.inline_send += u128::from(trace.ticket.get() == Some(&None));
            } else {
                row.missing += 1;
            }
            Some((Instant::now(), base))
        })
        .flatten();
        Self { trace, sent, mark }
    }

    fn close(&mut self, charge: impl FnOnce(&mut Fields, Instant, Instant)) {
        let Some((start, before)) = self.mark else {
            return;
        };
        let end = Instant::now();
        self.mark = observe(|costs, after| {
            let row = if self.sent {
                &mut costs.sent
            } else {
                &mut costs.device
            };
            // Without the positions of excluded intervals, leave the whole
            // slice in the parent's residual rather than guessing an overlap.
            if before == after {
                charge(row, start, end);
            } else {
                row.excluded += 1;
            }
            (Instant::now(), after)
        });
    }

    pub(crate) fn checked(&mut self, ready: bool, poisoned: bool) {
        self.close(|row, start, end| {
            row.ready += u128::from(ready);
            row.miss += u128::from(!ready);
            row.check_poison += u128::from(poisoned);
            if ready {
                row.ready_ns += (end - start).as_nanos();
            } else {
                row.miss_check_ns += (end - start).as_nanos();
            }
        });
    }

    pub(crate) fn quiet(&mut self, ok: bool) {
        self.close(|row, start, end| {
            row.quiet_ns += (end - start).as_nanos();
            row.quiet_errors += u128::from(!ok);
        });
    }

    pub(crate) fn lock(&mut self, ok: bool) {
        self.close(|row, start, end| {
            row.lock_ns += (end - start).as_nanos();
            row.lock_errors += u128::from(!ok);
        });
    }
}
