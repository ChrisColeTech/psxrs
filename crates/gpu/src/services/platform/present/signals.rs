//! One acquire slot (the presenter is synchronous), and image-indexed present ownership: each
//! swapchain image has `PER_IMAGE` render-finished semaphores, used in turn, each with the
//! maintenance1 fence of the present that waits on it. A semaphore is signalled again only after
//! its own present fence has signalled (G33), and the CPU waits for that fence only when the
//! semaphore comes round again, `PER_IMAGE` presents of that image later, by when it has long
//! signalled. The acquire fence is retired at the next acquire, not right after this one: the
//! submission that waits on the acquire semaphore has completed by then.
use crate::{constants::present as words, model::Error};
use ash::vk;

/// Render-finished semaphores, with their present fences, for each image.
const PER_IMAGE: usize = 2;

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
    /// `PER_IMAGE` slots for each image, image by image.
    images: Vec<Slot>,
    /// For each image, which of its slots `image` gives next.
    turn: Vec<usize>,
}

impl<D: SyncDevice> Signals<D> {
    pub fn create(device: D, count: usize) -> Result<Self, Error> {
        let mut result = Self {
            device,
            acquire: Slot::default(),
            images: Vec::new(),
            turn: vec![0; count],
        };
        result.acquire.semaphore = result.device.semaphore()?;
        result.acquire.fence = result.device.fence()?;
        for _ in 0..count * PER_IMAGE {
            // Install the owner before either allocation so partial creation is cleaned up.
            result.images.push(Slot::default());
            if let Some(slot) = result.images.last_mut() {
                slot.semaphore = result.device.semaphore()?;
                slot.fence = result.device.fence()?;
            }
        }
        Ok(result)
    }

    /// The acquire semaphore and fence, once the previous acquisition is retired (its fence
    /// waited and reset; the submission that consumed its semaphore completed long before).
    pub fn acquire(&mut self) -> Result<(vk::Semaphore, vk::Fence), Error> {
        Self::retire(&self.device, &mut self.acquire)?;
        Ok((self.acquire.semaphore, self.acquire.fence))
    }

    pub fn acquired(&mut self) {
        self.acquire.pending = true;
    }

    /// The next render-finished semaphore of `index`, with its present fence, once that
    /// slot's earlier present has let it go.
    pub fn image(&mut self, index: usize) -> Result<(vk::Semaphore, vk::Fence), Error> {
        let at = index * PER_IMAGE + self.turn[index];
        let slot = &mut self.images[at];
        // A submit fence is deliberately NOT used here. Only this slot's present fence.
        Self::retire(&self.device, slot)?;
        Ok((slot.semaphore, slot.fence))
    }

    /// The present of `index` was queued with the slot `image` gave: the next one is due.
    pub fn queued(&mut self, index: usize) {
        let at = index * PER_IMAGE + self.turn[index];
        self.images[at].pending = true;
        self.turn[index] = (self.turn[index] + 1) % PER_IMAGE;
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
