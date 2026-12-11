//! A kept cache file loaded into the device's cache (`pipeline_cache.rs`) on a thread of its
//! own: MoltenVK compiles every kept shader library as a cache is made from a file (a 33 MB
//! Second Son file held the window past the harness's 20 s, W3c), so the host doesn't wait.
//! The loaded cache takes the place of the one in use, with the pipelines made meanwhile
//! merged into it, while no pipeline is being made.

use std::path::Path;
use std::sync::PoisonError;

use ash::vk;

use super::{PipelineCache, unwrap};
use crate::model::Error;
use crate::services::platform::context::vk_error;

impl PipelineCache {
    /// Names the file the cache is kept in. `Ok`: a valid file's driver data, to be loaded;
    /// `Err`: the line saying why the cache starts empty.
    pub fn name_file(&self, path: &Path) -> Result<Vec<u8>, String> {
        if let Ok(mut file) = self.file.lock() {
            *file = Some(path.to_path_buf());
        }
        let shown = path.display();
        let bytes = std::fs::read(path)
            .map_err(|error| format!("pipeline cache {shown}: empty ({error})"))?;
        let payload = unwrap(&self.maker, &bytes)
            .map_err(|why| format!("pipeline cache {shown}: not used: {why}"))?;
        Ok(payload.to_vec())
    }

    /// Makes a cache from `payload` (slow), then puts it in place of the one in use, which is
    /// merged into it first.
    pub fn load(&self, device: &ash::Device, payload: &[u8]) -> Result<(), Error> {
        let info = vk::PipelineCacheCreateInfo::default().initial_data(payload);
        // SAFETY: payload is live through the call and was checked against this device.
        let loaded = unsafe { device.create_pipeline_cache(&info, None) }
            .map_err(|error| vk_error("pipeline-cache load", error))?;
        let mut handle = self.handle.write().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: both caches are this device's; `loaded` is ours alone and no pipeline is
        // being made with `handle` while its write lock is held.
        let merged = unsafe { device.merge_pipeline_caches(loaded, &[*handle]) };
        let (kept, gone) = match merged {
            Ok(()) => (loaded, *handle),
            Err(_) => (*handle, loaded),
        };
        *handle = kept;
        // SAFETY: `gone` is no longer named by `handle`, and nothing else holds it.
        unsafe { device.destroy_pipeline_cache(gone, None) };
        merged.map_err(|error| vk_error("pipeline-cache merge", error))
    }

    /// Marks a load as begun or ended; an end wakes whoever waits for it.
    pub fn set_loading(&self, loading: bool) {
        let (state, changed) = &self.loading;
        *state.lock().unwrap_or_else(PoisonError::into_inner) = loading;
        changed.notify_all();
    }

    /// Returns once no file is being loaded.
    pub fn wait_loaded(&self) {
        let (state, changed) = &self.loading;
        let mut loading = state.lock().unwrap_or_else(PoisonError::into_inner);
        while *loading {
            loading = changed
                .wait(loading)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}
