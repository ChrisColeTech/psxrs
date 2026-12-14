//! Adjacent lane checkpoints share an Instant. Only the nested sent call gets its own
//! pair. None of these intervals contributes to the v1 classified counter.
use std::time::Instant;

use super::enabled;
use super::scopes::{active, exclusive};

#[derive(Clone, Copy)]
pub(crate) enum Step {
    Formats,
    Stores,
    Buffers,
    Lengths,
    Inputs,
    Ranges,
    Land,
    Sent,
}

const NAMES: [&str; 8] = [
    "formats",
    "store_formats",
    "buffer_memory",
    "known_dwords",
    "lane_inputs",
    "ranges",
    "land_other",
    "sent",
];

#[derive(Debug, Default)]
pub(super) struct Resolve {
    steps: [(u64, u128); NAMES.len()],
    sent_base: Option<u128>,
    sent_errors: u64,
    residual: u128,
    pub invalid: u64,
}

impl Resolve {
    pub(super) fn proofs(&self) -> (u64, u128) {
        self.steps[Step::Sent as usize]
    }

    fn charge(&mut self, step: Step, elapsed: u128, before: u128, after: u128) {
        let mut own = exclusive(elapsed, before, after);
        if matches!(step, Step::Land) {
            // Check containment separately for each attempt, even on a retry or error.
            let total = self.steps[Step::Sent as usize].1;
            let sent = self
                .sent_base
                .take()
                .and_then(|base| total.checked_sub(base));
            own = own.and_then(|ns| ns.checked_sub(sent?));
        }
        self.invalid += u64::from(own.is_none());
        let (count, ns) = &mut self.steps[step as usize];
        *count += 1;
        *ns += own.unwrap_or_default();
    }

    pub(super) fn finish(&mut self, parent: u128) {
        self.invalid += u64::from(self.sent_base.is_some());
        let billed: u128 = self.steps.iter().map(|pair| pair.1).sum();
        self.invalid += u64::from(billed > parent);
        self.residual = parent.saturating_sub(billed);
    }

    pub(super) fn merge(&mut self, next: &Self) {
        for ((count, ns), (calls, time)) in self.steps.iter_mut().zip(next.steps) {
            *count += calls;
            *ns += time;
        }
        self.sent_errors += next.sent_errors;
        self.residual += next.residual;
        self.invalid += next.invalid;
    }

    pub(super) fn line(&self, name: &str, parent: u128) -> String {
        let fields = NAMES
            .iter()
            .zip(self.steps)
            .map(|(step, (count, ns))| format!("{step}_calls={count} {step}_ns={ns}"))
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "dispatch-resolve v=1 {name} resolve_ns={parent} {fields} sent_errors={} \
             residual_ns={} invalid={}",
            self.sent_errors, self.residual, self.invalid
        )
    }
}

pub(crate) struct Lane(Option<(Instant, Step, u128)>);

impl Lane {
    pub(crate) fn start() -> Self {
        if !enabled() {
            return Self(None);
        }
        Self(active(|_, base| (Instant::now(), Step::Formats, base)))
    }

    pub(crate) fn next(&mut self, step: Step) {
        self.close(Some(step));
    }

    fn close(&mut self, next: Option<Step>) {
        let Some((start, step, base)) = self.0 else {
            return;
        };
        let now = Instant::now();
        self.0 = active(|call, after| {
            let row = &mut call.row.resolve;
            row.charge(step, (now - start).as_nanos(), base, after);
            if matches!(next, Some(Step::Land)) {
                row.sent_base = Some(row.steps[Step::Sent as usize].1);
            }
            next.map(|step| (now, step, after))
        })
        .flatten();
    }
}

impl Drop for Lane {
    fn drop(&mut self) {
        self.close(None);
    }
}

pub(crate) fn missing_proof() {
    if super::recorder_cost::enabled() {
        active(|call, _| {
            if call.row.resolve.sent_base.is_some() {
                call.row.missing_proof();
            }
        });
    }
}

/// The proof may also be queried outside lane resolution. Only bill a reached label.
pub(crate) fn sent<E>(work: impl FnOnce() -> Result<(), E>) -> Result<(), E> {
    if !enabled() {
        return work();
    }
    let start = active(|call, base| call.row.resolve.sent_base.map(|_| (Instant::now(), base)));
    let proof = start.flatten().and_then(|_| super::recorder_cost::begin());
    let result = work();
    if let Some(base) = proof {
        super::recorder_cost::end(base);
    }
    if let Some(Some((clock, base))) = start {
        let elapsed = clock.elapsed().as_nanos();
        active(|call, after| {
            let row = &mut call.row.resolve;
            row.charge(Step::Sent, elapsed, base, after);
            row.sent_errors += u64::from(result.is_err());
        });
    }
    result
}

#[cfg(test)]
#[path = "../tests/dispatch_cost_resolve.rs"]
mod tests;
