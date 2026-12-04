use super::signals::SyncDevice;
use crate::constants::present::WAIT_NS;
use crate::model::Error;
use crate::services::platform::context::{Context, vk_error};
use ash::vk;
use std::sync::Arc;

pub(super) struct VulkanSync(pub Arc<Context>);

impl SyncDevice for VulkanSync {
    fn semaphore(&self) -> Result<vk::Semaphore, Error> {
        // SAFETY: live device; returned handle is owned by Signals.
        unsafe {
            self.0
                .device
                .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
        }
        .map_err(|error| vk_error("present semaphore creation", error))
    }
    fn fence(&self) -> Result<vk::Fence, Error> {
        // SAFETY: live device; returned handle is owned by Signals.
        unsafe {
            self.0
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)
        }
        .map_err(|error| vk_error("present fence creation", error))
    }
    fn wait(&self, fence: vk::Fence) -> Result<(), Error> {
        // SAFETY: pending acquire/present fence, exclusively owned by the presenter.
        unsafe { self.0.device.wait_for_fences(&[fence], true, WAIT_NS) }
            .map_err(|error| vk_error("presentation retirement wait", error))
    }
    fn reset(&self, fence: vk::Fence) -> Result<(), Error> {
        // SAFETY: Signals resets only after a successful wait.
        unsafe { self.0.device.reset_fences(&[fence]) }
            .map_err(|error| vk_error("presentation fence reset", error))
    }
    fn destroy_semaphore(&self, semaphore: vk::Semaphore) {
        // SAFETY: no queue users; present/acquire fences retired, or never submitted.
        unsafe { self.0.device.destroy_semaphore(semaphore, None) };
    }
    fn destroy_fence(&self, fence: vk::Fence) {
        // SAFETY: no pending owner, or null partial construction.
        unsafe { self.0.device.destroy_fence(fence, None) };
    }
}
