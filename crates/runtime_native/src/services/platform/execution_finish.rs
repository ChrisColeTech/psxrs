//! On the finishing thread: libc's hook, then shared HLE's bounded key-destructor passes.
//! Reference ordering and four-pass semantics live in os::startup_thread_specific_finish.
use std::cell::RefCell;
use std::sync::atomic::Ordering;

use super::execution::call_guest_args;
use super::execution_guest_calls::GuestCalls;
use crate::RuntimeError;

impl GuestCalls {
    pub(crate) fn set_exit_hook(
        &self,
        entry: u64,
    ) -> Result<os::GuestCallResult, os::RegistryError> {
        if entry == 0
            || self
                .inner
                .exit_hook
                .compare_exchange(0, entry, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
        {
            return Err(os::RegistryError::new(
                "native guest call",
                "thread exit hook",
                "null or already registered",
            ));
        }
        Ok(os::GuestCallResult {
            thread: Self::current().0,
            value: 0,
        })
    }

    pub(crate) fn finish(&self) -> Result<(), RuntimeError> {
        let hook = self.inner.exit_hook.load(Ordering::SeqCst);
        if hook != 0 {
            call_guest_args(hook, [0; 6])?;
        }
        let registry = &self.inner.registry;
        if !registry.contains(os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT) {
            return Ok(());
        }
        let args = FinishArgs {
            calls: self,
            pair: RefCell::new([0; 16]),
        };
        loop {
            let result = registry
                .call(os::Call {
                    backend: os::Backend::Native,
                    thread: Self::current().0,
                    module: os::RUNTIME_LIBRARY,
                    nid: os::THREAD_SPECIFIC_NEXT,
                    caller: 0,
                    args: &args,
                })
                .map_err(|error| {
                    RuntimeError::new("native thread finish", "key destructors", error.to_string())
                })?;
            if result == os::Value::Integer(0) {
                return Ok(());
            }
            let pair = *args.pair.borrow();
            let mut entry = [0; 8];
            let mut value = [0; 8];
            entry.copy_from_slice(&pair[..8]);
            value.copy_from_slice(&pair[8..]);
            call_guest_args(
                u64::from_le_bytes(entry),
                [u64::from_le_bytes(value), 0, 0, 0, 0, 0],
            )?;
        }
    }
}

// This runtime-only call has one opaque output token, never a title-supplied pointer.
struct FinishArgs<'a> {
    calls: &'a GuestCalls,
    pair: RefCell<[u8; 16]>,
}

impl os::Args for FinishArgs<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        (index == 0).then_some(1)
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), os::RegistryError> {
        if address != 1 || bytes.len() != 16 {
            return Err(os::RegistryError::new(
                "native finish",
                "output",
                "invalid pair",
            ));
        }
        self.pair.borrow_mut().copy_from_slice(bytes);
        Ok(())
    }
    fn guest_call(&self, call: os::GuestCall) -> Result<os::GuestCallResult, os::RegistryError> {
        self.calls.call(call)
    }
}
