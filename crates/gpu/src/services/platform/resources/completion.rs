//! Generation-tagged fence proofs stay valid after a slot is reused.
use super::super::context::{Context, vk_error};
use super::fence_state::{Outcome, State};
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::{Completion, Done};
use crate::services::platform::in_flight::probe;
use ash::vk::{self, Handle};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

pub(super) struct Fence {
    #[cfg(not(test))]
    context: Arc<Context>,
    #[cfg(test)]
    context: fence_tests::Owner,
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
    fn state(&self) -> Result<std::sync::MutexGuard<'_, State>, Error> {
        self.state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))
    }

    pub fn waited(&self) -> Result<std::time::Duration, Error> {
        Ok(self.state()?.waited)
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
            #[cfg(not(test))]
            context: Arc::clone(context),
            #[cfg(test)]
            context: fence_tests::Owner::Device(Arc::clone(context)),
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
        #[cfg(test)]
        self.context.observe(&proxy);
        let named = self
            .joined
            .wait_while(proxy, |it| matches!(it, Proxy::Pending));
        named.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn arm(self: &Arc<Self>) -> Result<(Done, probe::Proof), Error> {
        let tracing = probe::enabled();
        let mut state = self.state()?;
        let serial = state.arm(|| {
            *self.proxy.lock().unwrap_or_else(PoisonError::into_inner) = Proxy::Own;
            #[cfg(test)]
            if matches!(self.context, fence_tests::Owner::Cpu(_)) {
                return Ok(());
            }
            // SAFETY: the prior generation completed, and every waiter holds this mutex.
            unsafe { self.context.device.reset_fences(&[self.handle]) }
                .map_err(|error| vk_error("fence reset", error))
        })?;
        let proof = state.track(self.handle.as_raw(), tracing);
        Ok((Done::new(self.clone(), serial), proof))
    }

    pub fn fail(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.fail();
        }
    }

    fn wait(&self, serial: u64) -> Result<(), Error> {
        let mut state = self.state()?;
        let proof = state.proof();
        state.wait(serial, || match self.proxy() {
            Proxy::Other(fence, serial) => fence.wait(serial),
            #[cfg(test)]
            Proxy::Own if let fence_tests::Owner::Cpu(cpu) = &self.context => cpu.wait(),
            // SAFETY: this generation was submitted; mutex excludes reset and other waiters.
            Proxy::Own | Proxy::Pending => unsafe {
                self.context
                    .device
                    .wait_for_fences(&[self.handle], true, u64::MAX)
            }
            .map_err(|error| {
                // Publish before vk_error can start the asynchronous loss report.
                if let Some(proof) = proof {
                    proof.note(serial, "wait failed");
                }
                vk_error("fence wait", error)
            }),
        })
    }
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
        self.outcome(serial) != Outcome::Pending
    }
}

impl Fence {
    fn outcome(&self, serial: u64) -> Outcome {
        let Ok(mut state) = self.state.lock() else {
            return Outcome::Failed;
        };
        let proxy = self.proxy.lock().map_or(Proxy::Pending, |it| it.clone());
        state.poll(serial, || match proxy {
            Proxy::Other(fence, serial) => fence.outcome(serial),
            Proxy::Pending => Outcome::Pending,
            #[cfg(test)]
            Proxy::Own if let fence_tests::Owner::Cpu(cpu) = &self.context => cpu.poll(),
            Proxy::Own => {
                // SAFETY: this generation was submitted; the mutex excludes a reset meanwhile.
                // An error is not "signalled": the next `wait` reports it.
                match unsafe { self.context.device.get_fence_status(self.handle) } {
                    Ok(true) => Outcome::Signalled,
                    _ => Outcome::Pending,
                }
            }
        })
    }
}

impl Drop for Fence {
    fn drop(&mut self) {
        #[cfg(test)]
        if matches!(self.context, fence_tests::Owner::Cpu(_)) {
            return;
        }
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

#[cfg(test)]
#[path = "tests/fence_wait.rs"]
mod fence_tests;
