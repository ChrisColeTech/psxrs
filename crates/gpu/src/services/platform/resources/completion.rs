//! Generation-tagged fence proofs stay valid after a slot is reused.
use super::super::context::{Context, vk_error};
use super::fence_state::State;
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use ash::vk;
use std::sync::{Arc, Mutex};

pub(super) struct Fence {
    context: Arc<Context>,
    pub handle: vk::Fence,
    state: Mutex<State>,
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
        }))
    }

    pub fn arm(self: &Arc<Self>) -> Result<Done, Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))?;
        let serial = state.arm(|| {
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
        state.wait(serial, || {
            // SAFETY: this generation was submitted; mutex excludes reset and other waiters.
            unsafe {
                self.context
                    .device
                    .wait_for_fences(&[self.handle], true, u64::MAX)
            }
            .map_err(|error| vk_error("fence wait", error))
        })
    }
}

impl Completion for Fence {
    fn wait(&self, serial: u64) -> Result<(), Error> {
        self.wait(serial)
    }

    fn is_done(&self, serial: u64) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        state.poll(serial, || {
            // SAFETY: this generation was submitted; the mutex excludes a reset meanwhile. An
            // error is not "signalled": the next `wait` reports it.
            unsafe { self.context.device.get_fence_status(self.handle) }.unwrap_or(false)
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
