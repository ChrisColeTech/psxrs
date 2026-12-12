//! Generation-tagged fence proofs stay valid after a slot is reused. A generation has two
//! proofs (docs/waves/FEED-FL.md, change 1): its work's end, which a reader of its results
//! waits for (`Completion`, `completion_results.rs`), and its fence, which proves the driver
//! done with its command buffer and queries too, waited for before they are reused (`settle`).
use super::super::context::{Context, vk_error};
use super::fence_state::State;
use crate::constants::overlap as words;
use crate::model::Error;
use crate::services::completion::Done;
use ash::vk;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

#[path = "completion_results.rs"]
mod results;
pub(super) use results::timeline_reached;

/// Where a submission's end shows on the stream's timeline: the semaphore and the value it
/// signals once the device has ended its work.
pub(super) type End = (vk::Semaphore, u64);

pub(super) struct Fence {
    context: Arc<Context>,
    pub handle: vk::Fence,
    state: Mutex<State>,
    /// Whose fence proves this generation, and where its work's end shows: work joined with
    /// others' into one submission (`command_joined.rs`) is settled by the last one's fence,
    /// the one that submission signals, and ended by its own value on the timeline. On MoltenVK
    /// the timeline is signalled before the command buffer's completion handlers have run,
    /// which still read its query pools: so the fence, not the timeline, proves it reusable.
    named: Mutex<Named>,
    joined: Condvar,
}

#[derive(Clone)]
struct Named {
    proxy: Proxy,
    /// `None`: the fence proves the end too.
    end: Option<End>,
}

#[derive(Clone)]
enum Proxy {
    Own,
    /// Reserved, not yet joined: the submit thread names the fence.
    Pending,
    Other(Arc<Fence>, u64),
}

const OWN: Named = Named {
    proxy: Proxy::Own,
    end: None,
};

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
            named: Mutex::new(OWN),
            joined: Condvar::new(),
        }))
    }

    /// This generation is reserved for a joined submission; `joined_to` names its fence.
    pub fn joining(&self) {
        let pending = Named {
            proxy: Proxy::Pending,
            end: None,
        };
        *self.named.lock().unwrap_or_else(PoisonError::into_inner) = pending;
    }

    /// This generation is settled by `last`'s generation (its own fence when `None`), and its
    /// work's end shows at `end` (the fence shows it when `None`).
    pub fn joined_to(&self, last: Option<(Arc<Fence>, u64)>, end: Option<End>) {
        let proxy = last.map_or(Proxy::Own, |(fence, serial)| Proxy::Other(fence, serial));
        *self.named.lock().unwrap_or_else(PoisonError::into_inner) = Named { proxy, end };
        self.joined.notify_all();
    }

    /// The generation last armed.
    pub fn serial(&self) -> u64 {
        self.state.lock().map_or(0, |state| state.sent())
    }

    /// Whose fence settles this generation and where its end shows, once they are named.
    fn named(&self) -> Named {
        let named = self.named.lock().unwrap_or_else(PoisonError::into_inner);
        let pending = |it: &Named| matches!(it.proxy, Proxy::Pending);
        // One the submit thread holds is sent once it knows a thread waits.
        let _waiting = pending(&named).then(super::command_waiters::waiting);
        let named = self.joined.wait_while(named, |it| pending(it));
        named.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn arm(self: &Arc<Self>) -> Result<Done, Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))?;
        let serial = state.arm(|| {
            *self.named.lock().unwrap_or_else(PoisonError::into_inner) = OWN;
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

    /// Waits until the fence proves the generation: the device has ended its work and the
    /// driver is done with its command buffer and queries. Before those are reused.
    pub fn settle(&self, serial: u64) -> Result<(), Error> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| Error::Driver(words::LOCK.into()))?;
        let proxy = self.named().proxy;
        state.wait(serial, || self.wait_fence(proxy))
    }

    /// Whether `settle` would return at once; waits for nothing.
    pub fn settled(&self, serial: u64) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        let named = self
            .named
            .lock()
            .map_or(Proxy::Pending, |it| it.proxy.clone());
        state.poll(serial, || self.fence_signalled(named))
    }

    /// Waits for the fence that settles a generation named by `proxy`.
    fn wait_fence(&self, proxy: Proxy) -> Result<(), Error> {
        match proxy {
            Proxy::Other(fence, serial) => fence.settle(serial),
            // SAFETY: this generation was submitted; the state's mutex excludes a reset and
            // other waiters.
            Proxy::Own | Proxy::Pending => unsafe {
                self.context
                    .device
                    .wait_for_fences(&[self.handle], true, u64::MAX)
            }
            .map_err(|error| vk_error("fence wait", error)),
        }
    }

    /// Whether the fence that settles a generation named by `proxy` is signalled.
    fn fence_signalled(&self, proxy: Proxy) -> bool {
        match proxy {
            Proxy::Other(fence, serial) => fence.settled(serial),
            Proxy::Pending => false,
            Proxy::Own => {
                // SAFETY: this generation was submitted; the mutex excludes a reset meanwhile.
                // An error is not "signalled": the next `settle` reports it.
                unsafe { self.context.device.get_fence_status(self.handle) }.unwrap_or(false)
            }
        }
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
