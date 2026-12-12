//! What the command thread makes itself once the binding thread has made every draw handed to
//! it (`docs/waves/FLWIN-BIND.md`): a draw whose pixel program stores texels to an image in
//! guest memory, which is drawn alone and its image written back before anything else reads
//! it (`docs/waves/M7.md` §20; one that stores only to render targets is queued like any
//! other, `docs/waves/FLWIN-BACK.md`), every draw when the binding thread is off, and the
//! live reads' finish before a write.

use os::GuestAccess;

use super::super::request_draw::Shell;
use super::super::{DeviceRenderer, binds};
use crate::model::Error;
use crate::services::flushes::Flush;

impl DeviceRenderer {
    /// Makes the draw here, after the draws handed off before it.
    pub(super) fn made_here(
        &mut self,
        shell: Shell,
        memory: &dyn GuestAccess,
    ) -> Result<(), Error> {
        let mut state = self.binds.now("a draw made here")?;
        let request = binds::built(shell, &mut state, memory)?;
        // A store to a render target goes to the device's image there and writes nothing back
        // (`bound_texture::stored_image`): such a draw is recorded with the batch, as any draw
        // is; the batch's barriers order it against the target's other uses. Only a store to
        // guest memory is drawn alone and written back.
        if !request.writes_back() {
            state.live.note(&request);
            return state.recorder.record(request);
        }
        let backs = self.recorder.record_stored(request)?;
        for (texture, levels) in backs {
            super::super::compute_wave_images::write_levels(memory, &texture, &levels)?;
        }
        state.pool.forget_textures();
        drop(state);
        self.watch.check(memory, "a stored draw's write-back");
        Ok(())
    }

    /// Finishes the draws so far when one of them reads guest memory at `written` as it runs.
    pub(super) fn finish_live_reads(&mut self, written: Option<(u64, u64)>) -> Result<(), Error> {
        let mut state = self.binds.now("a guest write")?;
        if !state.live.read_at(written) {
            return Ok(());
        }
        state.live.clear();
        drop(state);
        self.recorder.finish(Flush::LiveRead)
    }
}
