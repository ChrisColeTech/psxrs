//! `Args::guest_call` for the single-process run: a guest thread's spawn, join, detach and exit,
//! a guest function run on the calling thread, and the thread-exit hook — each one call into the
//! image (`LiftImage`), on the calling guest thread.

use os::{GuestCall, GuestCallResult, RegistryError};

use super::access::Access;

/// `scePthreadOnce`'s run-and-join thread: the default 1 MiB guest stack.
const INVOKE_STACK: u64 = 1 << 20;

fn refused(kind: &'static str, detail: impl Into<String>) -> RegistryError {
    RegistryError::new("guest call", kind, detail)
}

fn answered(thread: u64, value: u64) -> Result<GuestCallResult, RegistryError> {
    Ok(GuestCallResult { thread, value })
}

impl Access {
    /// `Args::guest_call`, on the calling guest thread `thread`.
    pub(super) fn guest_call(
        &self,
        thread: u64,
        call: GuestCall,
    ) -> Result<GuestCallResult, RegistryError> {
        if matches!(call, GuestCall::Current) {
            return answered(thread, 0);
        }
        super::refuse_call(&self.closed, &call)?;
        let image = &self.image;
        match call {
            GuestCall::Current => answered(thread, 0),
            GuestCall::Spawn(context) => {
                let entry = context.entry;
                let spawned = image.spawn(
                    entry,
                    context.argument,
                    context.stack_size,
                    context.detached,
                );
                let spawned = spawned.ok_or_else(|| refused("spawn", "no free thread"))?;
                answered(spawned, 0)
            }
            GuestCall::Join { thread } => {
                let value = image.join(thread);
                let value = value.ok_or_else(|| refused("join", format!("thread {thread}")))?;
                answered(thread, value)
            }
            GuestCall::Detach { thread } => {
                if !image.detach(thread) {
                    return Err(refused("detach", format!("thread {thread}")));
                }
                answered(thread, 0)
            }
            GuestCall::Exit { .. } => {
                image.exit_thread();
                Err(refused("exit", "the thread returned from its exit"))
            }
            GuestCall::Invoke { entry, argument } => self.invoke(entry, argument),
            GuestCall::Function { entry, arguments } => {
                let value = image.call_function(entry, &arguments);
                let value =
                    value.ok_or_else(|| refused("function", format!("{entry:#x} halted")))?;
                answered(0, value)
            }
            GuestCall::ThreadExitHook { entry } => {
                image.set_exit_hook(entry);
                answered(0, 0)
            }
        }
    }

    /// `scePthreadOnce`'s run-and-join: a fresh thread, waited for here.
    fn invoke(&self, entry: u64, argument: u64) -> Result<GuestCallResult, RegistryError> {
        let spawned = self.image.spawn(entry, argument, INVOKE_STACK, false);
        let spawned = spawned.ok_or_else(|| refused("invoke", "no free thread"))?;
        let value = self.image.join(spawned);
        let value = value.ok_or_else(|| refused("invoke", format!("thread {spawned}")))?;
        answered(spawned, value)
    }
}
