//! What the threads that queue draws ask of the recorder without the device's lock, and the
//! two handles (`docs/waves/FLWIN-BIND.md`): the command thread's, which ends the binding
//! thread's draws before it queues anything, and the binding thread's own.

use std::sync::{Arc, MutexGuard, PoisonError};

use super::{DrawnTargets, Recorder};
use crate::model::Error;
use crate::services::command_thread::CommandThread;
use crate::services::platform::TableImageIndex;
use crate::services::renderer::request::{DepthSpec, DrawRequest, KeptTexture, TextureKey};

impl Recorder {
    /// The binding thread's handle: it queues the draws handed to it, ending nothing first.
    pub fn for_binds(&self) -> Self {
        Self {
            binds: None,
            ..self.clone()
        }
    }

    /// From now on this handle ends the draws handed to `binds` before it queues anything or
    /// takes the device, so nothing of this thread reaches the queue ahead of them.
    pub fn drains(&mut self, binds: Arc<CommandThread>) {
        self.binds = Some(binds);
    }

    /// Ends the binding thread's draws, when this handle has one to wait for.
    pub(super) fn quiet(&self) -> Result<(), Error> {
        match &self.binds {
            Some(binds) => Ok(binds.drain()?),
            None => Ok(()),
        }
    }

    /// The requests recorded since the last call, for the pool to use again.
    pub fn returned(&self) -> Vec<DrawRequest> {
        self.returned
            .lock()
            .map(|mut it| std::mem::take(&mut *it))
            .unwrap_or_default()
    }

    fn targets(&self) -> MutexGuard<'_, DrawnTargets> {
        self.targets.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Without the device's lock: every target is made by a draw, and every draw's targets
    /// are noted here before it is recorded (`note_targets`). The target a texture at
    /// `address` reads, the draw's own (`drawn`) among them (`DrawnTargets::sampled_target`).
    pub fn sampled_target(&self, address: u64, drawn: &[u64]) -> Option<u64> {
        self.targets().sampled_target(address, drawn)
    }

    /// The targets a draw recorded outside the queue makes (`gfx10.rs`, HTILE draws).
    pub fn note_targets(&mut self, request: &DrawRequest) {
        self.targets().note(request);
    }

    /// A target made outside a draw, as one drawn before (`draw_replay.rs`).
    pub fn note_made(&mut self, address: u64, depth: Option<&DepthSpec>) {
        self.targets().note_made(address, depth);
    }

    /// Without the device's lock: the cache's own (`KeptIndex`).
    pub fn kept_texture(&self, key: &TextureKey) -> Option<KeptTexture> {
        self.textures.kept(key)
    }

    pub fn table_images(&self) -> &TableImageIndex {
        &self.table_images
    }

    pub fn robust_buffers(&self) -> bool {
        self.robust
    }
}
