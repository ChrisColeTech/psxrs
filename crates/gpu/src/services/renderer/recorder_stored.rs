//! A draw whose pixel program stores to an image, drawn now (`recorder.rs`): the queue is
//! drained, the draw runs to its end, and its image is read back so the caller can write guest
//! memory (`execution.rs`, `docs/waves/M7.md` §20).

use super::{Recorder, own_targets};
use crate::model::Error;
use crate::services::renderer::request::{DrawRequest, StoredBack};

impl Recorder {
    /// Draws a request whose pixel program stores texels to an image, now: the draws queued
    /// before it are drained, it runs to its end, and its image is read back so the caller can
    /// write guest memory (`execution.rs`). Its request is not pooled: a stored draw is rare,
    /// and the answer's texels are the caller's.
    pub fn record_stored(&mut self, mut request: DrawRequest) -> Result<Vec<StoredBack>, Error> {
        request.feedback = own_targets(&request);
        self.note_targets(&request);
        self.device()?.record_stored(&request)
    }
}
