//! The device's one queue and the lock that every use of it takes (G37). Vulkan requires the
//! user to synchronize a queue: two `vkQueueSubmit` calls on it at once are undefined, and so is
//! `vkQueuePresentKHR` with either, and `vkDeviceWaitIdle` needs every queue of the device. The
//! validation layer saw the window's thread and `lift-import` submit at once (READS.md, (g),
//! the Tetris validation run). Each call holds the lock only for itself; waiting on its fence
//! is done after, without it.
//!
//! The stream's submissions (draw batches and wave-model runs, `Commands::send`) are also
//! chained on one timeline semaphore, each waiting for the one before it on the device: a
//! barrier orders memory only for what Metal tracks, and the wave model reaches guest memory
//! by address, which it doesn't, so MoltenVK may start a command buffer before the one before
//! it ends (docs/waves/W3.md §7). The console's command processor runs them in order.

use std::sync::{Mutex, PoisonError};

use ash::vk;

use crate::model::Error;

/// The timeline the stream's submissions are chained on, and the value the last one signals.
#[derive(Default)]
struct Order {
    semaphore: vk::Semaphore,
    value: u64,
}

pub(crate) struct Queue {
    queue: vk::Queue,
    lock: Mutex<Order>,
}

/// What an ordered submission waits for and signals: the timeline, the value before it and
/// its own.
pub(crate) type Chain = (vk::Semaphore, u64, u64);

impl Queue {
    pub fn new(queue: vk::Queue) -> Self {
        Self {
            queue,
            lock: Mutex::new(Order::default()),
        }
    }

    /// Runs `work` with the queue while no other use of it runs: a submit, a present or a
    /// wait for the device to be idle.
    pub fn with<T>(&self, work: impl FnOnce(vk::Queue) -> T) -> T {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        work(self.queue)
    }

    /// As `with`, for a submission in the stream's order: `work` waits for the timeline's
    /// value and signals the next, which counts once it is submitted.
    pub fn ordered(
        &self,
        device: &ash::Device,
        work: impl FnOnce(vk::Queue, Chain) -> Result<(), vk::Result>,
    ) -> Result<Result<(), vk::Result>, Error> {
        let mut order = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        if order.semaphore == vk::Semaphore::null() {
            let mut kind = vk::SemaphoreTypeCreateInfo::default()
                .semaphore_type(vk::SemaphoreType::TIMELINE)
                .initial_value(0);
            let create = vk::SemaphoreCreateInfo::default().push_next(&mut kind);
            // SAFETY: the device is live and the create info points to live values.
            let made = unsafe { device.create_semaphore(&create, None) };
            let made = made.map_err(|error| super::context::vk_error("stream timeline", error));
            order.semaphore = made?;
        }
        let chain = (order.semaphore, order.value, order.value + 1);
        let submitted = work(self.queue, chain);
        if submitted.is_ok() {
            order.value += 1;
        }
        Ok(submitted)
    }

    /// Frees the timeline; the device must be idle (`Context`'s drop).
    pub fn destroy(&self, device: &ash::Device) {
        let order = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        if order.semaphore != vk::Semaphore::null() {
            // SAFETY: the device is idle, so no submission waits for or signals it.
            unsafe { device.destroy_semaphore(order.semaphore, None) };
        }
    }
}

#[cfg(test)]
#[path = "tests/queue.rs"]
mod tests;
