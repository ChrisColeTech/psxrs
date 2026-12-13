//! Optional scalar adjacency evidence. Nothing here supplies a binding or extends a lease.
use super::super::DrawObjects;
use super::{Map, Row, Window};
use crate::services::renderer::request::DrawRequest;

#[path = "recorder_resources_slots.rs"]
mod slots;
use slots::{Owners, Snapshot};

pub(super) fn settings() -> Option<Window> {
    let mut window = Window::parse(&std::env::var("PSXRS_DIAG_RECORDER_MAP").ok()?)?;
    window.counts = std::env::var("PSXRS_DIAG_RECORDER_RESOURCES").as_deref() == Ok("counts");
    Some(window)
}

#[derive(Default)]
pub(super) struct Counts {
    previous: Option<Snapshot>,
    observed: bool,
}

impl Counts {
    // Discard on failure, missing D, or seal (before transferring the map to the writer).
    pub(super) fn finish(&mut self, keep: bool) {
        if !keep || !self.observed {
            self.previous = None;
        }
        self.observed = false;
    }
}

impl Map {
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
        // Require an uninterrupted R,D suffix; never compare tokens after a boundary.
        let adjacent = queued
            && continued
            && matches!(
                self.rows.as_slice(),
                [.., Row('R', b, p, _), Row('D', _, _, _)] if (*b, *p) == (self.batch, self.pass)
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
        self.push('R', row);
    }
}

#[cfg(test)]
#[path = "tests/recorder_resources.rs"]
mod tests;
