//! A wave-model dispatch with images made later, in stream order, as a draw is
//! (docs/waves/FEED-FL.md, change 2). Such a dispatch needs the device with every draw before
//! it recorded: on the command thread that meant waiting for both binding stages and then the
//! recorder. Instead it is handed to the binding stage behind the draws handed off before it:
//! there its T#s, S#s and texels are read from guest memory, where a draw's are, so its reads
//! see every write ordered before it; then it is queued on the recorder, which records it
//! behind those draws (`compute_wave_later_record.rs`). The command thread goes on.
//!
//! Only a dispatch that writes no guest memory, uses no GDS and stores only to drawn targets
//! goes this way: nothing the host reads changes when it runs, so no later read waits for it.
//! The wave runner and the texel cache are shared with it; before the command thread uses the
//! runner again (`images_recorded`), the dispatches handed on are recorded, so the stream's
//! runs stay in the order of the packets.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use os::GuestAccess;
use shader::ShaderBinary;

use super::DeviceRenderer;
use super::compute_state::{DispatchState, Key};
use super::compute_wave::pipeline_key;
use super::stages::words_at;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::WaveRunner;

#[path = "compute_wave_later_record.rs"]
mod record;
use record::Later;

/// What the command thread shares with the threads that make a dispatch later.
pub(super) type Shared<T> = Arc<Mutex<T>>;

/// The shared value, or an error naming a poisoned lock.
pub(super) fn held<T>(shared: &Mutex<T>) -> Result<MutexGuard<'_, T>, Error> {
    let poisoned = |_| Error::Driver("the wave runner's lock is poisoned".into());
    shared.lock().map_err(poisoned)
}

/// Whether image dispatches are made later (`PSXRS_DIAG_IMAGES_LATER=0` turns it off).
fn wanted() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var("PSXRS_DIAG_IMAGES_LATER").is_ok_and(|it| it == "0"))
}

impl DispatchState {
    /// The wave runner, made at its first use.
    pub(super) fn runner_made(&mut self) -> Result<Shared<WaveRunner>, Error> {
        if let Some(runner) = &self.runner {
            return Ok(Arc::clone(runner));
        }
        let (context, bank) = (Arc::clone(&self.context), self.wave_bank.clone());
        let made = WaveRunner::create(context, bank, Arc::clone(&self.flight))?;
        let made = Arc::new(Mutex::new(made));
        self.runner = Some(Arc::clone(&made));
        Ok(made)
    }
}

impl DeviceRenderer {
    /// Hands the dispatch to the binding stage when it can be made later: true once handed.
    pub(super) fn dispatch_later(
        &mut self,
        binary: &ShaderBinary,
        key: Key,
        groups: [u32; 3],
        memory: &dyn GuestAccess,
        hash: u64,
    ) -> Result<bool, Error> {
        // A key the lane path runs stays there.
        let lane = super::compute_lane::wanted() && !self.compute.lane.waved.contains(&key);
        let not = |why| {
            crate::services::measured::bind_drains::later(why);
            Ok(false)
        };
        if !wanted() || self.binds.inline() || memory.sections().is_none() {
            return not("not wanted");
        }
        if lane {
            return not("on the lane path");
        }
        let Ok(module) = self.compute.wave_module(&key, binary, memory)? else {
            return not("no wave module");
        };
        if module.images.is_empty() {
            return not("no image");
        }
        if module.writes_memory || module.uses_gds {
            return not("writing memory");
        }
        // Each image it stores to is a target a draw handed to the recorder made: targets are
        // only ever added, so it is one where the binding stage binds it too.
        let user = &binary.registers.user_sgprs;
        for image in module.images.iter().filter(|image| image.stored) {
            let words = words_at(&image.texture, user, memory, 8)?;
            let words = words.get(..8).and_then(|it| it.try_into().ok());
            let at = Texture::from_words(words.unwrap_or_default()).address;
            if image.short || self.recorder.sampled_target(at, &[]) != Some(at) {
                return not("storing to no drawn target");
            }
        }
        // It writes no guest memory: no host read waits for it.
        let writes = Vec::new();
        let later = Later {
            key: pipeline_key(&key, &module, hash),
            module,
            user: user.clone(),
            groups,
            writes,
            runner: self.compute.runner_made()?,
            texels: Arc::clone(&self.compute.texels),
            hash,
        };
        self.binds
            .hand_off_work(memory, move |state, memory| later.bind(state, memory))?;
        self.later = true;
        crate::services::measured::bind_drains::later("made");
        // Its stores reach only drawn targets; the binding stage forgets the texture reads.
        self.compute.wrote = false;
        Ok(true)
    }

    /// The image dispatches handed on are recorded: before the command thread uses the wave
    /// runner, the device or the binding stages' state again.
    pub(super) fn images_recorded(&mut self) -> Result<(), Error> {
        if !std::mem::take(&mut self.later) {
            return Ok(());
        }
        self.binds.drain("an image dispatch made later")?;
        drop(self.recorder.device()?);
        Ok(())
    }
}
