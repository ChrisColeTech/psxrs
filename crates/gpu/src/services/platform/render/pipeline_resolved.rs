//! A draw's pipeline resolved once, by the thread that queues the draw (`docs/waves/REC-FL.md`,
//! change 3). Before, the queueing thread made the draw's key and looked it up to ask for its
//! build, and the recorder made the same key again and looked it up again to take it.
//!
//! - **Resolved as it is queued** (`resolve`): the key, and the pipeline when the bank has it
//!   built (one look under the bank's lock, which also queues a build the bank lacks).
//! - **Kept for the draws after it**: the queueing thread keeps the last pipeline it resolved
//!   (`resolve`'s `last`); a draw whose key equals that one, every field compared, takes it with no
//!   look. A key is everything its pipeline is made from (`pipeline_key.rs`), so an equal key
//!   is the same pipeline: the comparison is the check, nothing else can make it stale. Only a
//!   built pipeline is kept, and it lives as long as a draw or the keeper holds it.
//! - **Taken by the recorder** (`take_resolved`): that pipeline when the draw's feedback layouts
//!   are the key's (`pipeline_key::feedback`, the recorder's to know); else the key, with them,
//!   is taken as before.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::{DrawRequest, Error, Pipeline, PipelineBank, PipelineKey};

/// A queued draw's pipeline, as its queueing thread resolved it.
#[derive(Clone)]
pub(crate) struct Resolved {
    key: Arc<PipelineKey>,
    /// Built when it was resolved; `None` while it is queued or being built.
    pipeline: Option<Arc<Pipeline>>,
}

impl PipelineBank {
    /// The draw's pipeline as far as the bank has it now; a build it lacks is queued. `last`
    /// is the last built pipeline the caller resolved, kept for the draws after it.
    pub fn resolve(
        self: &Arc<Self>,
        request: &DrawRequest,
        last: &mut Option<Resolved>,
    ) -> Resolved {
        self.counts[0].fetch_add(1, Ordering::Relaxed);
        let key = PipelineKey::new(request);
        if let Some(kept) = (last.as_ref()).filter(|it| *it.key == key) {
            return kept.clone();
        }
        let (pipeline, queue) = self.flight.ready_or_queue(&key);
        if queue && self.pool.threads() > 0 {
            self.build_on_worker(key.clone(), true);
        }
        let resolved = Resolved {
            key: Arc::new(key),
            pipeline,
        };
        if resolved.pipeline.is_some() {
            *last = Some(resolved.clone());
        }
        resolved
    }

    /// The draw's pipeline: the resolved one when it was built and the draw's feedback layouts
    /// are its key's; otherwise the resolved key with them, as `take` gives it.
    pub(in crate::services::platform::render) fn take_resolved(
        self: &Arc<Self>,
        resolved: Resolved,
        feedback: (bool, bool),
    ) -> Result<Arc<Pipeline>, Error> {
        if resolved.key.feedback == feedback
            && let Some(pipeline) = resolved.pipeline
        {
            return Ok(pipeline);
        }
        let mut key = Arc::unwrap_or_clone(resolved.key);
        key.feedback = feedback;
        self.take(key)
    }
}

impl crate::services::platform::RenderDevice {
    /// Records a PS4 draw (`record_overlapped`) with the pipeline resolved as it was queued.
    pub fn record_resolved(
        &mut self,
        request: &DrawRequest,
        resolved: Resolved,
    ) -> Result<(), Error> {
        self.held.resolved = Some(resolved);
        let recorded = self.record_overlapped(request);
        // Taken by the draw's objects; a draw refused before them leaves it.
        self.held.resolved = None;
        recorded
    }
}

#[cfg(test)]
#[path = "tests/pipeline_resolved.rs"]
mod tests;
