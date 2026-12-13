//! The import slots (protocol 2): one block of shared memory between the host and
//! `lift-image.exe`, with a slot per guest thread (its id is its index), and two named events per
//! slot. The runner's side is `lift/runner_transport_c/slots.rs`; the two layouts are checked
//! against each other by `lift/tests/runner_slots.rs`. Windows-only: the macOS host serves imports
//! in-process (docs/13 §3.3), so only the environment variable name is shared here.

/// The environment variable that names the block for the image; its events add `-door`,
/// `-q<slot>` (a request is ready) and `-a<slot>` (its answer is ready).
#[cfg(windows)]
pub const ENV: &str = "PSXRS_LIFT_SLOTS";
/// The block's first word, and the layout's version after it.
#[cfg(windows)]
pub const MAGIC: u32 = 0x5458_4c53;
#[cfg(windows)]
pub const VERSION: u32 = 1;
/// One per guest thread id (`LX_THREADS`).
#[cfg(windows)]
pub const SLOTS: usize = 256;
#[cfg(windows)]
pub const HEADER_BYTES: usize = 64;
/// Reserved header word after `stop`: request main's cooperative return without
/// tearing down the transport (pending host calls still need their answers).
#[cfg(windows)]
pub const CANCEL_MAIN: usize = 12;
#[cfg(windows)]
pub const SLOT_BYTES: usize = 320;
#[cfg(windows)]
pub const BLOCK_BYTES: usize = HEADER_BYTES + SLOTS * SLOT_BYTES;
/// A slot's `state`.
#[cfg(windows)]
pub const IDLE: i32 = 0;
#[cfg(windows)]
pub const REQUEST: i32 = 1;
#[cfg(windows)]
pub const ANSWER: i32 = 2;
/// A slot's `active`: its thread has made a call, or has ended.
#[cfg(windows)]
pub const IN_USE: i32 = 1;
#[cfg(windows)]
pub const RETIRED: i32 = 2;
/// An answer's `kind`.
#[cfg(windows)]
pub const ERROR: u32 = 0;
#[cfg(windows)]
pub const INTEGER: u32 = 1;
#[cfg(windows)]
pub const FLOAT: u32 = 2;
/// Not an answer: the host asks the waiting thread to call a guest function (its address in
/// `value`, its four arguments in the first `integers`) and to post what it returned.
#[cfg(windows)]
pub const CALL: u32 = 3;
/// The `index` of a thread's post that carries a called function's result (`integers[0]`) and
/// whether it halted (`integers[1]`), rather than an import.
#[cfg(windows)]
pub const RESULT: u32 = u32::MAX;
/// The `index` of a title's hook (`lift::title_hooks`) rather than an import: its id in
/// `integers[0]`, the sixteen general registers in the sixteen vector words. The host writes the
/// registers back there and answers `INTEGER` with the hook's answer (0 or 1).
#[cfg(windows)]
pub const HOOK: u32 = u32::MAX - 1;
/// Where a slot's vector words start, which carry a hook's registers.
#[cfg(windows)]
pub const VECTORS: usize = 96;
/// How long either side spins on the other before it sleeps on the slot's event. A call that is
/// answered within this costs no system call on either side; a thread that waits longer costs
/// nothing more than an event wait.
#[cfg(windows)]
pub const SPIN_MICROS: u64 = 25;
