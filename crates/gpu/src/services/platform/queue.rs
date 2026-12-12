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

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use ash::vk;

use crate::model::Error;

/// The timeline the stream's submissions are chained on, the value the last one signals, and
/// the last value whose submission was made (less than `value` while one reserved is not).
#[derive(Default)]
struct Order {
    semaphore: vk::Semaphore,
    value: u64,
    sent: u64,
}

impl Order {
    /// The timeline, made at its first use.
    fn timeline(&mut self, device: &ash::Device) -> Result<vk::Semaphore, Error> {
        if self.semaphore == vk::Semaphore::null() {
            let mut kind = vk::SemaphoreTypeCreateInfo::default()
                .semaphore_type(vk::SemaphoreType::TIMELINE)
                .initial_value(0);
            let create = vk::SemaphoreCreateInfo::default().push_next(&mut kind);
            // SAFETY: the device is live and the create info points to live values.
            let made = unsafe { device.create_semaphore(&create, None) };
            let made = made.map_err(|error| super::context::vk_error("stream timeline", error));
            self.semaphore = made?;
        }
        Ok(self.semaphore)
    }
}

pub(crate) struct Queue {
    queue: vk::Queue,
    lock: Mutex<Order>,
    /// Woken when a reserved submission is made.
    sent: Condvar,
    /// Whether the submit thread holds and joins reserved submissions (`command_joined.rs`),
    /// chosen from the driver at the device's creation (`driver_settings::joins_submissions`).
    /// Without, each reservation is its own `vkQueueSubmit`, made at once.
    joins: AtomicBool,
    /// Whether the driver orders every encoder after the one before it (psxrs's MoltenVK,
    /// `patched_driver::switch_on`, ISSREF item 1): then a submission signals the timeline
    /// but does not wait for it on the device.
    chained: AtomicBool,
}

/// What an ordered submission waits for and signals: the timeline, the value before it and
/// its own.
pub(crate) type Chain = (vk::Semaphore, u64, u64);

impl Queue {
    pub fn new(queue: vk::Queue, joins: bool, chained: bool) -> Self {
        Self {
            queue,
            lock: Mutex::new(Order::default()),
            sent: Condvar::new(),
            joins: AtomicBool::new(joins),
            chained: AtomicBool::new(chained),
        }
    }

    /// Whether submissions skip the timeline wait (`chained`).
    pub fn chained(&self) -> bool {
        self.chained.load(Ordering::Relaxed)
    }

    /// A test runs both forms on one device.
    #[cfg(test)]
    pub fn set_chained(&self, chained: bool) {
        self.chained.store(chained, Ordering::Relaxed);
    }

    /// Whether reserved submissions are held and joined (`joins`).
    pub fn joins(&self) -> bool {
        self.joins.load(Ordering::Relaxed)
    }

    /// A test runs both forms on one device.
    #[cfg(test)]
    pub fn set_joins(&self, joins: bool) {
        self.joins.store(joins, Ordering::Relaxed);
    }

    /// The lock, once every reserved submission is submitted (`reserve`).
    fn settled(&self) -> MutexGuard<'_, Order> {
        let order = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let pending = |order: &mut Order| order.sent < order.value;
        // The submit thread may hold one (`command_waiters.rs`): it is sent once it knows.
        let held = order.sent < order.value && self.joins();
        let _waiting = held.then(super::resources::waiting);
        let settled = self.sent.wait_while(order, pending);
        settled.unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` with the queue while no other use of it runs: a submit, a present or a
    /// wait for the device to be idle; after every reserved submission.
    pub fn with<T>(&self, work: impl FnOnce(vk::Queue) -> T) -> T {
        let _held = self.settled();
        work(self.queue)
    }

    /// As `with`, for a submission in the stream's order: `work` waits for the timeline's
    /// value and signals the next, which counts once it is submitted.
    pub fn ordered(
        &self,
        device: &ash::Device,
        work: impl FnOnce(vk::Queue, Chain) -> Result<(), vk::Result>,
    ) -> Result<Result<(), vk::Result>, Error> {
        let mut order = self.settled();
        let chain = (order.timeline(device)?, order.value, order.value + 1);
        let submitted = work(self.queue, chain);
        if submitted.is_ok() {
            order.value += 1;
            order.sent = order.value;
        }
        Ok(submitted)
    }

    /// The next place in the stream's order, for a submission made later on another thread
    /// (`submit_reserved`, `resources/command_handoff.rs`). Every other use of the queue waits
    /// until it is submitted, so the host submits in the stream's order and no submission
    /// waits on the device for one not yet submitted.
    pub fn reserve(&self, device: &ash::Device) -> Result<Chain, Error> {
        let mut order = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let chain = (order.timeline(device)?, order.value, order.value + 1);
        order.value += 1;
        Ok(chain)
    }

    /// Submits the reservation `chain` once those before it are submitted. `work` must signal
    /// the chain's value, even when its submission fails (with an empty one): later
    /// submissions wait for it. The lock is not held while `work` runs (MoltenVK encodes in
    /// it), so a reservation is not held up meanwhile: every other use of the queue waits
    /// until this one counts as made, and a later reserved one until those before it are.
    pub fn submit_reserved<T>(&self, chain: Chain, work: impl FnOnce(vk::Queue) -> T) -> T {
        let order = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let earlier = |order: &mut Order| order.sent < chain.1;
        drop((self.sent.wait_while(order, earlier)).unwrap_or_else(PoisonError::into_inner));
        let done = work(self.queue);
        let mut order = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        order.sent = order.sent.max(chain.2);
        self.sent.notify_all();
        done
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
