//! A subdivision of Part::Before only. Never charge these observations to Call::classified:
//! the existing parent scope already excludes its children and bills its own time once.
use std::time::Instant;

use super::enabled;
use super::scopes::{active, exclusive};

#[derive(Debug, Default)]
pub(super) struct Before {
    none: u64,
    some: u64,
    skipped: u64,
    sent: u64,
    completed: u64,
    send_errors: u64,
    device_errors: u64,
    unsent_ns: u128,
    send_ns: u128,
    device_ns: u128,
    residual_ns: u128,
    pub invalid: u64,
}

impl Before {
    pub(super) fn devices(&self) -> (u64, u128) {
        (self.sent, self.device_ns)
    }

    fn own(&mut self, elapsed: u128, before: u128, after: u128) -> u128 {
        let own = exclusive(elapsed, before, after);
        self.invalid += u64::from(own.is_none());
        own.unwrap_or_default()
    }

    pub(super) fn finish(&mut self, parent: u128) {
        // Check before merging: another packet's residual must not hide an overcharge.
        let timed = self.unsent_ns + self.send_ns + self.device_ns;
        self.residual_ns = parent.saturating_sub(timed);
        if timed > parent
            || self.none + self.some != self.skipped + self.sent + self.send_errors
            || self.sent != self.completed + self.device_errors
        {
            self.invalid += 1;
        }
    }

    pub(super) fn merge(&mut self, next: &Self) {
        self.none += next.none;
        self.some += next.some;
        self.skipped += next.skipped;
        self.sent += next.sent;
        self.completed += next.completed;
        self.send_errors += next.send_errors;
        self.device_errors += next.device_errors;
        self.unsent_ns += next.unsent_ns;
        self.send_ns += next.send_ns;
        self.device_ns += next.device_ns;
        self.residual_ns += next.residual_ns;
        self.invalid += next.invalid;
    }

    pub(super) fn line(&self, name: &str, parent: u128) -> String {
        format!(
            "dispatch-before v=1 {name} calls={} stored_none={} stored_some={} skipped={} \
             sent={} completed={} errors={} send_errors={} device_errors={} before_ns={parent} \
             unsent_ns={} send_ns={} device_ns={} residual_ns={} invalid={}",
            self.none + self.some,
            self.none,
            self.some,
            self.skipped,
            self.sent,
            self.completed,
            self.send_errors + self.device_errors,
            self.send_errors,
            self.device_errors,
            self.unsent_ns,
            self.send_ns,
            self.device_ns,
            self.residual_ns,
            self.invalid
        )
    }
}

/// No borrow held while the renderer works. Follow its existing short circuits; on the
/// disabled path there is no clock read or TLS access.
pub(crate) struct Probe(Option<(Instant, u128)>);

impl Probe {
    pub(crate) fn start() -> Self {
        if !enabled() {
            return Self(None);
        }
        Self(active(|_, excluded| (Instant::now(), excluded)))
    }

    fn mark(&mut self, more: bool, note: impl FnOnce(&mut Before, u128)) {
        let Some((start, before)) = self.0 else {
            return;
        };
        let elapsed = start.elapsed().as_nanos();
        self.0 = active(|call, after| {
            let row = &mut call.row.before;
            let own = row.own(elapsed, before, after);
            note(row, own);
            more.then(|| (Instant::now(), after))
        })
        .flatten();
    }

    pub(crate) fn checked(&mut self, stored: bool, needed: bool) {
        self.mark(needed, |row, ns| {
            row.some += u64::from(stored);
            row.none += u64::from(!stored);
            row.skipped += u64::from(!needed);
            row.unsent_ns += ns;
        });
    }

    pub(crate) fn sent(&mut self, ok: bool) {
        self.mark(ok, |row, ns| {
            row.sent += u64::from(ok);
            row.send_errors += u64::from(!ok);
            row.send_ns += ns;
        });
    }

    pub(crate) fn device(mut self, ok: bool) {
        self.mark(false, |row, ns| {
            row.completed += u64::from(ok);
            row.device_errors += u64::from(!ok);
            row.device_ns += ns;
        });
    }
}

#[cfg(test)]
#[path = "../tests/dispatch_cost_before.rs"]
mod tests;
