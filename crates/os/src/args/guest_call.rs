//! The lifecycle a guest call crosses the HLE boundary with: the thread it runs on, the kinds of
//! call a backend performs, and what a finished call returns. Kept apart from the argument ABI in
//! `args.rs`: these name guest threads and entries, that names registers and memory.

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuestThreadContext {
    pub entry: u64,
    pub argument: u64,
    pub stack_size: u64,
    pub detached: bool,
    pub priority: i32,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GuestCall {
    Current,
    Spawn(GuestThreadContext),
    Join {
        thread: u64,
    },
    Detach {
        thread: u64,
    },
    Exit {
        value: u64,
    },
    Invoke {
        entry: u64,
        argument: u64,
    },
    /// A guest function called with four integer arguments (a library calling back into the
    /// title: its allocators, its file reader, its event handler); the result is what it
    /// returns.
    Function {
        entry: u64,
        arguments: [u64; 4],
    },
    /// The guest function every guest thread calls, on itself, as it finishes
    /// (`_sceKernelSetThreadDtors`).
    ThreadExitHook {
        entry: u64,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GuestCallResult {
    pub thread: u64,
    pub value: u64,
}
