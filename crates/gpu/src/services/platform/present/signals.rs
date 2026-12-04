//! One acquire slot (the presenter is synchronous), and image-indexed present ownership.
use crate::{constants::present as words, model::Error};
use ash::vk;

pub(super) trait SyncDevice {
    fn semaphore(&self) -> Result<vk::Semaphore, Error>;
    fn fence(&self) -> Result<vk::Fence, Error>;
    fn wait(&self, fence: vk::Fence) -> Result<(), Error>;
    fn reset(&self, fence: vk::Fence) -> Result<(), Error>;
    fn destroy_semaphore(&self, semaphore: vk::Semaphore);
    fn destroy_fence(&self, fence: vk::Fence);
}

struct Slot {
    semaphore: vk::Semaphore,
    fence: vk::Fence,
    pending: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            semaphore: vk::Semaphore::null(),
            fence: vk::Fence::null(),
            pending: false,
        }
    }
}

pub(super) struct Signals<D: SyncDevice> {
    device: D,
    acquire: Slot,
    images: Vec<Slot>,
}

impl<D: SyncDevice> Signals<D> {
    pub fn create(device: D, count: usize) -> Result<Self, Error> {
        let mut result = Self {
            device,
            acquire: Slot::default(),
            images: Vec::new(),
        };
        result.acquire.semaphore = result.device.semaphore()?;
        result.acquire.fence = result.device.fence()?;
        for _ in 0..count {
            // Install the owner before either allocation so partial creation is cleaned up.
            result.images.push(Slot::default());
            if let Some(slot) = result.images.last_mut() {
                slot.semaphore = result.device.semaphore()?;
                slot.fence = result.device.fence()?;
            }
        }
        Ok(result)
    }

    pub fn acquire(&self) -> (vk::Semaphore, vk::Fence) {
        (self.acquire.semaphore, self.acquire.fence)
    }

    pub fn acquired(&mut self) {
        self.acquire.pending = true;
    }

    /// Also proves an acquisition not consumed by a submit can be destroyed on an error edge.
    pub fn acquired_ready(&mut self) -> Result<(), Error> {
        Self::retire(&self.device, &mut self.acquire)
    }

    pub fn image(&mut self, index: usize) -> Result<(vk::Semaphore, vk::Fence), Error> {
        let slot = &mut self.images[index];
        // A submit fence is deliberately NOT used here. Only this image's present fence.
        Self::retire(&self.device, slot)?;
        Ok((slot.semaphore, slot.fence))
    }

    pub fn queued(&mut self, index: usize) {
        self.images[index].pending = true;
    }

    pub fn drain(&mut self) -> Result<(), Error> {
        Self::retire(&self.device, &mut self.acquire)?;
        for slot in &mut self.images {
            Self::retire(&self.device, slot)?;
        }
        Ok(())
    }

    fn retire(device: &D, slot: &mut Slot) -> Result<(), Error> {
        if slot.pending {
            device.wait(slot.fence)?;
            slot.pending = false;
            device.reset(slot.fence)?;
        }
        Ok(())
    }
}

impl<D: SyncDevice> Drop for Signals<D> {
    fn drop(&mut self) {
        if let Err(error) = self.drain() {
            // No unproved destruction, reuse, or leaked handles on a retirement timeout.
            // Terminal process teardown is explicit; it is never claimed as recovery.
            eprintln!("{}: {error}", words::RETIRE_FATAL);
            std::process::abort();
        }
        for slot in std::iter::once(&self.acquire).chain(&self.images) {
            self.device.destroy_fence(slot.fence);
            self.device.destroy_semaphore(slot.semaphore);
        }
    }
}

#[cfg(test)]
#[path = "tests/signals.rs"]
mod tests;
