//! An image dispatch made later (`compute_wave_later.rs`): bound on the binding stage, where
//! its guest reads are made in stream order, then recorded on the recorder's thread behind the
//! draws queued before it. What only the device knows (whether it keeps a stored surface, a
//! stored target's format and so its channel order) is settled there.

use std::sync::Arc;

use os::GuestAccess;
use shader::WaveModule;
use shader::wave_layout::{PARAM_SLOT_WORDS, PARAM_STORE_ORDER_WORD, PARAM_USER_WORDS};

use super::super::binds::BindState;
use super::super::compute_state::refused;
use super::super::compute_store_orders::wave_order_word;
use super::super::compute_wave_images::{Bound, WaveRun, bound, dispatch};
use super::super::wave_texels::TexelCache;
use super::{Shared, held};
use crate::model::Error;
use crate::services::platform::{RenderDevice, WaveRunner};

/// What the dispatch needs from the command thread.
pub(super) struct Later {
    pub module: Arc<WaveModule>,
    /// Its pipeline's name (`pipeline_key`).
    pub key: u64,
    pub user: Vec<u32>,
    pub groups: [u32; 3],
    pub writes: Vec<(u64, u64)>,
    pub runner: Shared<WaveRunner>,
    pub texels: Shared<TexelCache>,
    /// The program, for a refusal's name.
    pub hash: u64,
}

impl Later {
    /// On the binding stage: reads its T#s, S#s and the texels of the images that are not
    /// drawn targets (every draw before it is queued, so its targets are noted), makes the
    /// runner's page table, and queues the rest on the recorder.
    pub fn bind(self, state: &mut BindState, memory: &dyn GuestAccess) -> Result<(), Error> {
        crate::services::platform::because("an image dispatch's reads");
        let hash = self.hash;
        let named =
            move |error: Error| refused(hash, format!("the wave model's run, later: {error}"));
        let sections = memory.sections();
        let sections = sections.ok_or_else(|| named(Error::Driver("no sections".into())))?;
        let recorder = &state.recorder;
        let is_target = |at: u64| recorder.sampled_target(at, &[]);
        let found = {
            let mut cache = held(&self.texels)?;
            bound(
                &self.module,
                &self.user,
                memory,
                &is_target,
                (None, &mut *cache),
            )
        };
        let found = found.map_err(named)?;
        if !found.written.is_empty() {
            let text = "a store to an image that is not a drawn target, made later".to_owned();
            return Err(refused(hash, text));
        }
        held(&self.runner)?.follow(sections).map_err(named)?;
        // Its stores change drawn targets: the texture reads before it are not the next's.
        state.pool.forget_textures();
        state
            .recorder
            .queue_with_device(move |device| self.record(device, found).map_err(named))
    }

    /// On the recorder's thread, the draws before it recorded: runs it with its images.
    fn record(self, device: &mut RenderDevice, found: Bound) -> Result<(), Error> {
        let Bound {
            mut images,
            samplers,
            mut params,
            stored,
            ..
        } = found;
        // A surface the device keeps is its own; texels read for it are not uploaded.
        for image in images.iter_mut() {
            if image.target.is_none() && device.keeps(&image.key) {
                image.texels = None;
            }
        }
        for (index, texture) in &stored {
            let word = params.get_mut(order_at(*index));
            let word = word.ok_or_else(|| Error::Driver("a stored slot past the params".into()))?;
            *word = wave_order_word(texture, Some(device))?;
        }
        super::super::wave_tsharps::drawn_stencil(device, &images);
        let run = WaveRun {
            module: &self.module,
            key: self.key,
            user: &self.user,
            groups: self.groups,
            gds: None,
            writes: Some(&self.writes),
        };
        let runner = &self.runner;
        device.dispatch_with(&images, &samplers, |images, samplers| {
            let mut runner = held(runner)?;
            runner.run_followed(&dispatch(&run, &params), (images, samplers), false)
        })
    }
}

/// Where the params hold the order word of the image at `index`: after the user words, in
/// its slot (`compute_wave_images.rs` `bound`).
fn order_at(index: usize) -> usize {
    let words = PARAM_USER_WORDS + index as u32 * PARAM_SLOT_WORDS + PARAM_STORE_ORDER_WORD;
    words as usize
}

#[cfg(test)]
#[path = "tests/compute_wave_later.rs"]
mod tests;
