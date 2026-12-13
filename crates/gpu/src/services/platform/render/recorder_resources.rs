//! Optional scalar adjacency evidence. Nothing here supplies a binding or extends a lease.
use std::hash::{BuildHasher, RandomState};
use std::sync::OnceLock;

use super::super::DrawObjects;
use super::{Map, Row, Window};
use crate::services::renderer::request::DrawRequest;

#[path = "recorder_resources_slots.rs"]
mod slots;
use slots::{Owners, Snapshot};
#[path = "recorder_resources_timing.rs"]
mod timing;
pub(in crate::services::platform::render) use timing::probe;

static REQUEST: OnceLock<Option<Window>> = OnceLock::new();

pub(super) fn window() -> Option<&'static Window> {
    let read = || {
        let mut w = Window::parse(&std::env::var("PSXRS_DIAG_RECORDER_MAP").ok()?)?;
        let mode = std::env::var("PSXRS_DIAG_RECORDER_RESOURCES");
        w.counts = matches!(mode.as_deref(), Ok("counts" | "timed"));
        w.seed = (mode.as_deref() == Ok("timed")).then(|| RandomState::new().hash_one(w.origin));
        Some(w)
    };
    REQUEST.get_or_init(read).as_ref()
}

impl Window {
    pub(super) fn resources(&self) -> Option<Box<Counts>> {
        self.counts.then(|| {
            Box::new(Counts {
                timing: self.seed.map(timing::Selection::new),
                ..Counts::default()
            })
        })
    }
}

#[derive(Default)]
pub(super) struct Counts {
    previous: Option<Snapshot>,
    observed: bool,
    timing: Option<timing::Selection>,
}

impl Counts {
    // Discard on failure, missing D, or seal (before transferring the map to the writer).
    pub(super) fn finish(&mut self, keep: bool) {
        if !keep || !self.observed {
            self.previous = None;
        }
        self.observed = false;
    }

    pub(super) fn end_job(&mut self, keep: bool) {
        if let Some(timing) = &mut self.timing {
            timing.clear();
        }
        self.finish(keep);
    }
}

impl Map {
    pub(super) fn version(&self) -> &'static str {
        match self.counts.as_deref() {
            Some(counts) if counts.timing.is_some() => "v3-timed",
            Some(_) => "v2-counts",
            None => "v1",
        }
    }

    pub(super) fn arm(&mut self) {
        if let Some(timing) = self.counts.as_mut().and_then(|c| c.timing.as_mut()) {
            timing.arm(self.origin);
        }
    }

    pub(in crate::services::platform::render) fn record_draw(
        &mut self,
        start: u64,
        request: &DrawRequest,
        objects: &DrawObjects,
        continued: bool,
    ) {
        self.observe(start, request, continued, || Owners::borrow(objects));
    }

    fn observe<'a, I: 'a, V: 'a, S: 'a>(
        &mut self,
        start: u64,
        request: &DrawRequest,
        continued: bool,
        owners: impl FnOnce() -> Owners<'a, I, V, S>,
    ) {
        self.draw(start, request);
        if self.counts.is_some() {
            self.resources_for_draw(request, continued, owners);
        }
    }

    #[inline(never)]
    fn resources_for_draw<'a, I: 'a, V: 'a, S: 'a>(
        &mut self,
        request: &DrawRequest,
        continued: bool,
        owners: impl FnOnce() -> Owners<'a, I, V, S>,
    ) {
        let Some(counts) = &mut self.counts else {
            return;
        };
        let previous = counts.previous.take();
        // Direct draws have neither recorder_start nor end_job. They invalidate the
        // predecessor but must not mark the next queued job as having emitted a D.
        let nested = std::mem::replace(&mut counts.observed, self.job[0] != 0);
        let Some(pixel) = &request.pixel else { return };
        if request.vertex.bound.len() != 2 || pixel.bound.len() != 14 || self.lost != 0 {
            return;
        }
        let queued = self.job[0] != 0 && self.batch != 0 && self.pass != 0 && !nested;
        // add::add holds the preceding draw after record::draw. In a continued pass its
        // owners are still live. Even discard/forget must emit B before the next batch's D.
        // Only the preceding R's optional timing row can intervene before this D.
        let adjacent = queued
            && continued
            && matches!(
                self.rows.as_slice(),
                [.., Row('R', b, p, _), Row('D', ..)]
                | [.., Row('R', b, p, _), Row('T', ..), Row('D', ..)]
                if (*b, *p) == (self.batch, self.pass)
            );
        let mut row = [0; 10];
        let current = Snapshot::read(&request.vertex.bound, &pixel.bound, owners(), &mut row);
        if !queued {
            row[0] |= 1;
        } else if let Some(current) = current {
            if adjacent && let Some(previous) = previous {
                current.compare(&previous, &mut row);
            }
            counts.previous = Some(current);
        }
        let sample = counts.timing.as_mut().and_then(timing::Selection::row);
        self.push('R', row);
        if let Some(fields) = sample {
            self.push('T', fields);
        }
    }
}

#[cfg(test)]
#[path = "tests/recorder_resources.rs"]
mod tests;
