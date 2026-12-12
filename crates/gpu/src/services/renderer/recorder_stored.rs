//! A draw whose pixel program stores to an image, drawn now (`recorder.rs`): the queue is
//! drained, the draw runs to its end, and its image is read back so the caller can write guest
//! memory (`execution.rs`, `docs/waves/M7.md` §20). And work queued with the device in the
//! draws' order: an image dispatch made later (`compute_wave_later.rs`).

use super::{QUEUED_DRAWS, Recorder, locked, own_targets};
use crate::model::Error;
use crate::services::platform::RenderDevice;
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

    /// Queues `work` with the device, after the draws queued before it, as a draw is queued;
    /// the caller waits while too many are queued.
    pub fn queue_with_device(
        &mut self,
        work: impl FnOnce(&mut RenderDevice) -> Result<(), Error> + Send + 'static,
    ) -> Result<(), Error> {
        self.quiet()?;
        let device = std::sync::Arc::clone(&self.device);
        self.thread.push_frame(Box::new(move || {
            let mut device = locked(&device).map_err(|error| error.into_registry("dispatch"))?;
            work(&mut device).map_err(|error| error.into_registry("dispatch"))
        }))?;
        Ok(self.thread.wait_ahead(QUEUED_DRAWS)?)
    }
}
