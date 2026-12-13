//! Command-thread opportunities for a skipped retirement to move to a later packet.
//! Observe the real in-order wait result, and test a detached copy of hazard metadata
//! against later host accesses. A match predicts a check, not a stall duration.

use super::{Name, Release, TRACE, packet_name};
use crate::constants::opcodes::*;
use crate::model::Error;
use crate::services::completion::Done;
use crate::services::executor::DeviceWrites;
use std::sync::Arc;

#[derive(Default, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Path {
    first: Name,
    work: Name,
    target: Name,
    wait: Name,
    block: Name,
    reason: Name,
    gap: Name,
}

impl Path {
    pub(super) fn fields(&self) -> [Name; 7] {
        [
            self.first,
            self.work,
            self.target,
            self.wait,
            self.block,
            self.reason,
            self.gap,
        ]
    }
}

#[derive(Default)]
pub(super) struct Next {
    pub(super) packet: Name,
    pub(super) path: Path,
    pub(super) packets: u64,
    pub(super) work: u64,
}

impl Next {
    pub(super) fn packet(&mut self, code: u8) {
        self.packet = packet_name(code);
        if self.path.first.is_empty() {
            self.path.first = self.packet;
        }
        if !self.path.block.is_empty() {
            return;
        }
        self.packets += 1;
        if matches!(
            code,
            DISPATCH_DIRECT
                | DISPATCH_INDIRECT
                | DRAW_INDEX_2
                | DRAW_INDEX_OFFSET_2
                | DRAW_INDEX_AUTO
                | DRAW_INDIRECT
                | DRAW_INDEX_INDIRECT
        ) {
            if self.path.work.is_empty() {
                self.path.work = self.packet;
            }
            self.work += 1;
        }
    }
}

impl Release {
    pub(super) fn overlaps(&self, at: u64, bytes: u64) -> bool {
        bytes > 0
            && self.class.bytes > 0
            && at < self.address.saturating_add(self.class.bytes)
            && self.address < at.saturating_add(bytes)
    }

    fn block(&mut self, reason: Name) {
        if self.next.path.block.is_empty() {
            self.next.path.block = if self.next.packet.is_empty() {
                "between"
            } else {
                self.next.packet
            };
            self.next.path.reason = reason;
            self.next.path.gap = match self.end.map(|end| end.elapsed().as_micros()) {
                None => "-",
                Some(0..100) => "<100us",
                Some(100..1000) => "<1ms",
                Some(1000..5000) => "<5ms",
                Some(_) => ">=5ms",
            };
        }
    }

    pub(super) fn host(&mut self, at: u64, bytes: u64, write: bool) {
        let same = self.overlaps(at, bytes);
        if same && self.next.path.target.is_empty() {
            self.next.path.target = if write { "write" } else { "read" };
        }
        if self.next.path.block.is_empty() {
            if same {
                self.block("target");
            } else if let Some(reason) = self
                .shadow
                .as_ref()
                .and_then(|writes| writes.reaches(at, bytes, write))
            {
                self.block(reason);
            }
        }
    }

    pub(super) fn waited(&mut self, body: &[u32], met: bool) {
        let same = match body {
            [control, low, high, ..] if control & 16 != 0 => {
                self.overlaps(u64::from(low & !3) | u64::from(*high) << 32, 4)
            }
            _ => false,
        };
        let kind = match (same, met) {
            (true, true) => "target-met",
            (true, false) => "target-flush",
            (false, true) => "other-met",
            (false, false) => "other-flush",
        };
        if self.next.path.wait.is_empty() {
            self.next.path.wait = kind;
        }
        if same && self.next.path.target.is_empty() {
            self.next.path.target = kind;
        }
        if !met {
            self.block(kind);
        }
    }
}

pub(crate) fn wait(body: &[u32], met: bool) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(last) = &mut trace.previous {
            last.waited(body, met);
        }
    });
}

pub(in crate::services::platform) fn full(cause: Name) {
    TRACE.with_borrow_mut(|trace| {
        if let Some(last) = &mut trace.previous {
            last.block(cause);
        }
    });
}

struct Observed(Arc<dyn DeviceWrites>);

pub(crate) fn observed(device: Arc<dyn DeviceWrites>) -> Arc<dyn DeviceWrites> {
    Arc::new(Observed(device))
}

impl DeviceWrites for Observed {
    fn release_submitted(&self) -> Result<Option<Done>, Error> {
        self.0.release_submitted()
    }

    fn before_host(&self, address: u64, length: u64, write: bool) -> Result<(), Error> {
        TRACE.with_borrow_mut(|trace| {
            if let Some(last) = &mut trace.previous {
                last.host(address, length, write);
            }
        });
        self.0.before_host(address, length, write)
    }

    fn sent(&self) -> Option<Done> {
        self.0.sent()
    }
}
