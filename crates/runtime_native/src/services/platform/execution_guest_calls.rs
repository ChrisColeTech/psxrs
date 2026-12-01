use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::execution::{ThreadBinding, call_guest_args, verify_stack_limits};
use super::execution_stop;
use super::execution_thread_local::ThreadLocalAllocation;
use crate::{RuntimeError, package::ThreadLocal};

thread_local! {
    static CURRENT: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
}

pub(crate) type ThreadResult = Result<u64, RuntimeError>;
pub(crate) struct ThreadEntry {
    pub(crate) handle: std::thread::JoinHandle<ThreadResult>,
    pub(crate) detached: bool,
}
type ThreadMap = BTreeMap<u64, ThreadEntry>;
type ThreadGuard<'a> = std::sync::MutexGuard<'a, ThreadMap>;

#[derive(Clone)]
pub(crate) struct GuestCalls {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    next: AtomicU64,
    pub(crate) threads: Mutex<ThreadMap>,
    tls: ThreadLocal,
    slot: u32,
    pub(crate) stopped: AtomicBool,
}

impl GuestCalls {
    pub(crate) fn new(tls: ThreadLocal, slot: u32) -> Self {
        Self {
            inner: Arc::new(Inner {
                next: AtomicU64::new(2),
                threads: Mutex::new(BTreeMap::new()),
                tls,
                slot,
                stopped: AtomicBool::new(false),
            }),
        }
    }

    pub(crate) fn bind_current(&self, handle: u64, thread_pointer: u64) {
        CURRENT.set((handle, thread_pointer));
    }

    pub(crate) fn current() -> (u64, u64) {
        CURRENT.get()
    }

    pub(crate) fn call(
        &self,
        call: os::GuestCall,
    ) -> Result<os::GuestCallResult, os::RegistryError> {
        match call {
            os::GuestCall::Current => Ok(os::GuestCallResult {
                thread: Self::current().0,
                value: 0,
            }),
            os::GuestCall::Spawn(context) => self.spawn(context),
            os::GuestCall::Join { thread } => self.join(thread),
            os::GuestCall::Detach { thread } => self.detach(thread),
            os::GuestCall::Invoke { entry, argument } => invoke(entry, [argument, 0, 0, 0]),
            os::GuestCall::Function { entry, arguments } => invoke(entry, arguments),
            os::GuestCall::Exit { .. } => Err(os::RegistryError::new(
                "native guest call",
                "exit",
                "nonlocal thread exit is not active",
            )),
            os::GuestCall::ThreadExitHook { .. } => Err(os::RegistryError::new(
                "native guest call",
                "thread exit hook",
                "thread finish callbacks are not active on the native backend",
            )),
        }
    }

    fn spawn(
        &self,
        context: os::GuestThreadContext,
    ) -> Result<os::GuestCallResult, os::RegistryError> {
        let handle = self.inner.next.fetch_add(1, Ordering::SeqCst);
        let calls = self.clone();
        let detached = context.detached;
        let name = if context.name.is_empty() {
            format!("psxrs-guest-{handle}")
        } else {
            context.name.clone()
        };
        let thread = std::thread::Builder::new()
            .name(name)
            .stack_size(context.stack_size as usize)
            .spawn(move || calls.run_thread(handle, context))
            .map_err(|error| {
                os::RegistryError::new("native guest call", "spawn", error.to_string())
            })?;
        self.threads()?.insert(
            handle,
            ThreadEntry {
                handle: thread,
                detached: false,
            },
        );
        if detached {
            self.detach(handle)?;
        }
        Ok(os::GuestCallResult {
            thread: handle,
            value: 0,
        })
    }

    fn run_thread(
        &self,
        handle: u64,
        context: os::GuestThreadContext,
    ) -> Result<u64, RuntimeError> {
        let tls = ThreadLocalAllocation::new(self.inner.tls.clone(), None)?;
        let tcb = tls.tcb();
        let _binding = ThreadBinding::new(self.inner.slot, tcb.cast())?;
        self.bind_current(handle, tcb as u64);
        verify_stack_limits(context.stack_size as usize)?;
        call_guest_args(context.entry, [context.argument, 0, 0, 0, 0, 0])
    }

    fn join(&self, thread: u64) -> Result<os::GuestCallResult, os::RegistryError> {
        if thread == Self::current().0 {
            return Err(os::RegistryError::new(
                "native guest call",
                "join",
                "self join",
            ));
        }
        let mut threads = self.threads()?;
        if threads.get(&thread).is_some_and(|entry| entry.detached) {
            return Err(os::RegistryError::new(
                "native guest call",
                "join",
                "detached thread",
            ));
        }
        let handle = threads
            .remove(&thread)
            .ok_or_else(|| os::RegistryError::new("native guest call", "join", "unknown thread"))?
            .handle;
        drop(threads);
        let value = super::execution_guest_calls_stop::join_contained(handle);
        if value.is_none() && self.inner.stopped.load(Ordering::SeqCst) {
            return Err(execution_stop::refused(format!(
                "join target {thread} ended during the lifecycle stop"
            )));
        }
        let value = value
            .ok_or_else(|| {
                os::RegistryError::new("native guest call", "join", "worker ended without a result")
            })?
            .map_err(guest_error)?;
        Ok(os::GuestCallResult { thread, value })
    }

    fn detach(&self, thread: u64) -> Result<os::GuestCallResult, os::RegistryError> {
        let mut threads = self.threads()?;
        let entry = threads.get_mut(&thread).ok_or_else(|| {
            os::RegistryError::new("native guest call", "detach", "unknown thread")
        })?;
        if entry.detached {
            return Err(os::RegistryError::new(
                "native guest call",
                "detach",
                "already detached",
            ));
        }
        entry.detached = true;
        Ok(os::GuestCallResult { thread, value: 0 })
    }

    fn threads(&self) -> Result<ThreadGuard<'_>, os::RegistryError> {
        self.inner
            .threads
            .lock()
            .map_err(|_| os::RegistryError::new("native guest call", "state", "lock poisoned"))
    }
}

fn invoke(entry: u64, [a, b, c, d]: [u64; 4]) -> Result<os::GuestCallResult, os::RegistryError> {
    call_guest_args(entry, [a, b, c, d, 0, 0])
        .map(|value| os::GuestCallResult { thread: 0, value })
        .map_err(guest_error)
}

fn guest_error(error: RuntimeError) -> os::RegistryError {
    os::RegistryError::new("native guest call", "execution", error.to_string())
}
