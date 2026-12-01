//! libSceRudp with no connection: the library's status, and what a context that is
//! connected to nothing answers.
//!
//! reference-matched: rps5e `ps5hle/src/rudp.rs:326-346` (status, recorded there as measured
//! on a console: 0xF8 bytes, the context count at 0x64), `:361-370` (packets to read; the
//! readable and writable sizes), `:413-419` (bind), `:460-471` (initiate), `:488-496` (read
//! and write).

use crate::Args;
use crate::startup_rudp::{INVALID_ARGUMENT, NOT_INITIALIZED, Shared, lock};

const CONNECTION_RESET: u64 = 0x8077_0009;
const CONNECTION_REFUSED: u64 = 0x8077_000a;
const NOT_ACCEPTABLE: u64 = 0x8077_0011;
const STATUS_BYTES: usize = 0xf8;
const STATUS_CONTEXTS_AT: usize = 0x64;

pub(crate) fn status(args: &dyn Args, rudp: &Shared) -> u64 {
    let output = args.integer(0).unwrap_or(0);
    let size = args.integer(1).unwrap_or(0);
    let contexts = {
        let rudp = lock(rudp);
        if !rudp.initialized {
            return NOT_INITIALIZED;
        }
        rudp.contexts.len() as u32
    };
    if output == 0 || size == 0 || size > STATUS_BYTES as u64 {
        return INVALID_ARGUMENT;
    }
    // Traffic and allocator counters are zero: nothing is sent, nothing allocated.
    let mut report = [0u8; STATUS_BYTES];
    report[STATUS_CONTEXTS_AT..STATUS_CONTEXTS_AT + 4].copy_from_slice(&contexts.to_le_bytes());
    match args.write_memory(output, &report[..size as usize]) {
        Ok(()) => 0,
        Err(_) => INVALID_ARGUMENT,
    }
}

/// A call on a context that has no connection: the context is checked, then `answer`.
fn on_context(args: &dyn Args, rudp: &Shared, answer: u64) -> u64 {
    match lock(rudp).check(args.integer(0).unwrap_or(0)) {
        0 => answer,
        refused => refused,
    }
}

/// Binding a live context, and counting the packets waiting on it (none), succeed.
pub(crate) fn idle(args: &dyn Args, rudp: &Shared) -> u64 {
    on_context(args, rudp, 0)
}

/// A read or a write on a context without a connection.
pub(crate) fn transfer(args: &dyn Args, rudp: &Shared) -> u64 {
    on_context(args, rudp, CONNECTION_RESET)
}

/// The readable or writable size of a context without a connection.
pub(crate) fn size(args: &dyn Args, rudp: &Shared) -> u64 {
    on_context(args, rudp, NOT_ACCEPTABLE)
}

/// There is no peer to reach.
pub(crate) fn initiate(args: &dyn Args, rudp: &Shared) -> u64 {
    let refused = match args.integer(1).unwrap_or(0) {
        0 => INVALID_ARGUMENT,
        _ => CONNECTION_REFUSED,
    };
    on_context(args, rudp, refused)
}
