//! The device's one queue and the lock that every use of it takes (G37). Vulkan requires the
//! user to synchronize a queue: two `vkQueueSubmit` calls on it at once are undefined, and so is
//! `vkQueuePresentKHR` with either, and `vkDeviceWaitIdle` needs every queue of the device. The
//! validation layer saw the window's thread and `lift-import` submit at once (READS.md, (g),
//! the Tetris validation run). Each call holds the lock only for itself; waiting on its fence
//! is done after, without it.

use std::sync::{Mutex, PoisonError};

use ash::vk;

pub(crate) struct Queue {
    queue: vk::Queue,
    lock: Mutex<()>,
}

impl Queue {
    pub fn new(queue: vk::Queue) -> Self {
        Self {
            queue,
            lock: Mutex::new(()),
        }
    }

    /// Runs `work` with the queue while no other use of it runs: a submit, a present or a
    /// wait for the device to be idle.
    pub fn with<T>(&self, work: impl FnOnce(vk::Queue) -> T) -> T {
        let _held = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        work(self.queue)
    }
}

#[cfg(test)]
#[path = "tests/queue.rs"]
mod tests;
