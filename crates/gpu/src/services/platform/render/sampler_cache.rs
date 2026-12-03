//! Bounded samplers for this renderer/device. Eviction drops cache ownership, never draw leases.
use super::sampler_key::SamplerKey;
use crate::constants::objects as words;
use crate::model::Error;
use crate::services::kept::Kept;
use crate::services::platform::context::{Context, vk_error};
use crate::services::renderer::request::SamplerSpec;
use ash::vk;
use std::sync::Arc;

trait SamplerDevice: Send + Sync {
    fn create(&self, key: &SamplerKey) -> Result<vk::Sampler, Error>;
    fn destroy(&self, handle: vk::Sampler);
}
struct VulkanSamplers(Arc<Context>);
impl SamplerDevice for VulkanSamplers {
    fn create(&self, key: &SamplerKey) -> Result<vk::Sampler, Error> {
        // SAFETY: the key's info has no pointers; the returned handle gets one owner below.
        unsafe { self.0.device.create_sampler(&key.info(), None) }
            .map_err(|error| vk_error(words::SAMPLER_CREATE, error))
    }
    fn destroy(&self, handle: vk::Sampler) {
        // SAFETY: the last immutable sampler owner drops only after every draw lease is released.
        unsafe { self.0.device.destroy_sampler(handle, None) };
    }
}

pub(super) struct Sampler {
    pub handle: vk::Sampler,
    device: Arc<dyn SamplerDevice>,
}
impl Drop for Sampler {
    fn drop(&mut self) {
        self.device.destroy(self.handle);
    }
}

pub(super) struct Samplers {
    held: Kept<SamplerKey, Sampler>,
    device: Arc<dyn SamplerDevice>,
    greatest: Option<f32>,
    pub created: u64,
}
impl Samplers {
    #[cfg(test)]
    pub fn test_limit(&mut self, limit: usize) {
        self.held = Kept::new(limit);
    }

    pub fn new(context: &Arc<Context>) -> Self {
        Self::with_device(
            Arc::new(VulkanSamplers(context.clone())),
            context.max_anisotropy,
            words::SAMPLERS,
        )
    }
    fn with_device(device: Arc<dyn SamplerDevice>, greatest: Option<f32>, limit: usize) -> Self {
        Self {
            held: Kept::new(limit),
            device,
            greatest,
            created: 0,
        }
    }
    pub fn get(&mut self, spec: &SamplerSpec) -> Result<Arc<Sampler>, Error> {
        let key = SamplerKey::new(spec, self.greatest);
        let (device, created) = (&self.device, &mut self.created);
        self.held.get_or(key, |key| {
            let handle = device.create(key)?;
            *created += 1;
            Ok(Sampler {
                handle,
                device: device.clone(),
            })
        })
    }
}

#[cfg(test)]
#[path = "tests/sampler_cache.rs"]
mod tests;
