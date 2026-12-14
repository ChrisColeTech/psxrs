//! The same additive fields at packet, program/path, spill and total level.
use super::super::{Call, Group, Row};
use super::{Costs, enabled};
use std::fmt::Write;

macro_rules! fields {
    ($($key:ident),+ $(,)?) => {
        #[derive(Debug, Default)]
        pub(super) struct Fields {
            $(pub $key: u128,)+
        }

        impl Fields {
            pub fn merge(&mut self, next: &Self) {
                $(self.$key += next.$key;)+
            }

            pub fn line(&self, source: &str, name: &str) -> String {
                let mut line = format!("recorder-cost v=1 source={source} {name}");
                $(let _ = write!(line, " {}={}", stringify!($key), self.$key);)+
                line
            }
        }
    };
}

fields!(
    parents,
    parent_ns,
    calls,
    missing,
    inline_send,
    repeated,
    composed,
    no_recorder,
    missing_done,
    ready,
    miss,
    check_poison,
    quiet_errors,
    lock_errors,
    drains,
    drain_errors,
    inline_drain,
    queue_poison,
    stopped,
    failed,
    dropped_seen,
    publication_poison,
    snapshots,
    ticketed,
    ahead,
    with_later,
    later_queued,
    later_pending,
    already_ended,
    snapshot_done,
    returned,
    beyond_snapshot,
    busy,
    unpublished,
    joined,
    target_ends,
    snapshot_ends,
    later_jobs,
    excluded,
    quiet_ns,
    lock_ns,
    ready_ns,
    miss_check_ns,
    drain_ns,
    prefix_ns,
    service_ns,
    publication_to_end_ns,
    later_ns,
    return_ns,
    unknown_ns,
    unmatched_ns,
    residual_ns,
    invalid,
);

impl Group {
    pub(in super::super) fn begin(&mut self, depth: usize) -> Option<Call> {
        let mut call = Call {
            depth,
            ..Call::default()
        };
        call.row.recorder = self.spare.take();
        self.active.replace(call)
    }

    pub(in super::super) fn recycle(&mut self, row: Row) {
        if let Some(mut costs) = row.recorder {
            *costs = Costs::default();
            self.spare = Some(costs);
        }
    }
}

impl Row {
    pub(in super::super) fn missing_proof(&mut self) {
        self.recorder
            .get_or_insert_with(Box::default)
            .sent
            .missing_done += 1;
    }

    pub(in super::super) fn merge_recorder(&mut self, next: &Self) {
        if let Some(next) = &next.recorder {
            let costs = self.recorder.get_or_insert_with(Box::default);
            costs.device.merge(&next.device);
            costs.sent.merge(&next.sent);
        }
    }

    pub(in super::super) fn finish_recorder(&mut self) {
        if enabled() {
            let costs = self.recorder.get_or_insert_with(Box::default);
            costs.device.finish(self.before.devices());
            costs.sent.finish(self.resolve.proofs());
            costs.sent.invalid += u128::from(costs.in_proof);
        }
    }
}

impl Fields {
    pub fn finish(&mut self, (calls, ns): (u64, u128)) {
        self.parents = calls.into();
        self.parent_ns = ns;
        let timed =
            self.quiet_ns + self.lock_ns + self.ready_ns + self.miss_check_ns + self.drain_ns;
        self.residual_ns = ns.saturating_sub(timed);
        let split = self.prefix_ns
            + self.service_ns
            + self.publication_to_end_ns
            + self.later_ns
            + self.return_ns
            + self.unknown_ns
            + self.unmatched_ns;
        self.invalid += u128::from(timed > ns || split != self.drain_ns);
    }
}
