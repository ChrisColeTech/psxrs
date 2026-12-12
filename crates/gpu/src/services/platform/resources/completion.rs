//! Generation-tagged fence proofs stay valid after a slot is reused.
use super::super::context::{Context, vk_error};
use super::fence_state::State;
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use ash::vk;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

pub(super) struct Fence {
    context: Arc<Context>,
    pub handle: vk::Fence,
    state: Mutex<State>,
    /// Whose fence proves this generation: work joined with others' into one submission
    /// (`command_joined.rs`) is proved by the last one's fence, the one that submission signals.
    /// Not the timeline: on MoltenVK it is signalled before the command buffer's completion
    /// handlers have run, which still read its query pools.
    proxy: Mutex<Proxy>,
    joined: Condvar,
}

#[derive(Clone)]
enum Proxy {
    Own,
    /// Reserved, not yet joined: the submit thread names the fence.
    Pending,
    Other(Arc<Fence>, u64),
}

impl Fence {
    pub fn waited(&self) -> Result<std::time::Duration, Error> {
        self.state
            .lock()
            .map(|state| state.waited)
            .map_err(|_| Error::Driver(words::LOCK.into()))
    }

    pub fn create(context: &Arc<Context>) -> Result<Arc<Self>, Error> {
        // SAFETY: ordinary unsignalled fence, owned until the last proof/command owner drops.
        let handle = unsafe {
            context
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)
        }
        .map_err(|error| vk_error("fence creation", error))?;
        Ok(Arc::new(Self {
            context: Arc::clone(context),
            handle,
            state: Mutex::new(State::default()),
            proxy: Mutex::new(Proxy::Own),
            joined: Condvar::new(),
        }))
    }

    /// This generation is reserved for a joined submission; `joined_to` names its fence.
    pub fn joining(&self) {
        *self.proxy.lock().unwrap_or_else(PoisonError::into_inner) = Proxy::Pending;
    }

    /// This generation is proved by `last`'s generation (its own fence when `None`).
    pub fn joined_to(&self, last: Option<(Arc<Fence>, u64)>) {
        let proxy = last.map_or(Proxy::Own, |(fence, serial)| Proxy::Other(fence, serial));
        *self.proxy.lock().unwrap_or_else(PoisonError::into_inner) = proxy;
        self.joined.notify_all();
    }

    /// The generation last armed.
    pub fn serial(&self) -> u64 {
        self.state.lock().map_or(0, |state| state.sent())
    }

    /// Whose fence proves this generation, once it is named.
    fn proxy(&self) -> Proxy {
        let proxy = self.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        // One the submit thread holds is sent once it knows a thread waits.
        let _waiting = matches!(*proxy, Proxy::Pending).then(super::command_waiters::waiting);
        let named = self
            .joined
            .wait_while(proxy, |it| matches!(it, Proxy::Pending));
        named.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn arm(self: &Arc<Self>) -> Result<Done, Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))?;
        let serial = state.arm(|| {
            *self.proxy.lock().unwrap_or_else(PoisonError::into_inner) = Proxy::Own;
            // SAFETY: the prior generation completed, and every waiter holds this mutex.
            unsafe { self.context.device.reset_fences(&[self.handle]) }
                .map_err(|error| vk_error("fence reset", error))
        })?;
        Ok(Done::new(self.clone(), serial))
    }

    pub fn fail(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.failed = true;
        }
    }

    fn wait(&self, serial: u64) -> Result<(), Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))?;
        let proxy = self.proxy();
        state.wait(serial, || match proxy {
            Proxy::Other(fence, serial) => fence.wait(serial),
            // SAFETY: this generation was submitted; mutex excludes reset and other waiters.
            Proxy::Own | Proxy::Pending => unsafe {
                self.context
                    .device
                    .wait_for_fences(&[self.handle], true, u64::MAX)
            }
            .map_err(|error| vk_error("fence wait", error)),
        })
    }
}

/// Waits up to `timeout` for the timeline `semaphore` to reach `value`. A wait that times out
/// or fails is the same here: the caller looks again (`timeline_reached`).
pub(super) fn timeline_wait_for(
    device: &ash::Device,
    (semaphore, value): (vk::Semaphore, u64),
    timeout: std::time::Duration,
) {
    let (semaphores, values) = ([semaphore], [value]);
    let info = vk::SemaphoreWaitInfo::default()
        .semaphores(&semaphores)
        .values(&values);
    let nanoseconds = u64::try_from(timeout.as_nanos()).unwrap_or(u64::MAX);
    // SAFETY: the semaphore is the stream's live timeline; the arrays outlive the call.
    let _ = unsafe { device.wait_semaphores(&info, nanoseconds) };
}

/// Whether the timeline `semaphore` has reached `value`; an error is "not yet".
pub(super) fn timeline_reached(device: &ash::Device, semaphore: vk::Semaphore, value: u64) -> bool {
    // SAFETY: the semaphore is the stream's live timeline.
    unsafe { device.get_semaphore_counter_value(semaphore) }.is_ok_and(|reached| reached >= value)
}

impl Completion for Fence {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        self.wait(serial)
    }

    fn is_done(&self, serial: u64) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        let proxy = self.proxy.lock().map_or(Proxy::Pending, |it| it.clone());
        state.poll(serial, || match proxy {
            Proxy::Other(fence, serial) => fence.is_done(serial),
            Proxy::Pending => false,
            Proxy::Own => {
                // SAFETY: this generation was submitted; the mutex excludes a reset meanwhile.
                // An error is not "signalled": the next `wait` reports it.
                unsafe { self.context.device.get_fence_status(self.handle) }.unwrap_or(false)
            }
        })
    }
}

impl Drop for Fence {
    fn drop(&mut self) {
        let safe = self.state.get_mut().is_ok_and(|state| state.idle());
        if !safe {
            // Keep the device alive with the uncertain fence until process exit.
            std::mem::forget(Arc::clone(&self.context));
            return;
        }
        // SAFETY: all submitted generations completed and no ticket remains.
        unsafe { self.context.device.destroy_fence(self.handle, None) };
    }
}
