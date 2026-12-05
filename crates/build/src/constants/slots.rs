//! The import slots (protocol 2): one block of shared memory between the host and
//! `lift-image.exe`, with a slot per guest thread (its id is its index), and two named events per
//! slot. The runner's side is `lift/runner_transport_c/slots.rs`; the two layouts are checked
//! against each other by `lift/tests/runner_slots.rs`.

/// The environment variable that names the block for the image; its events add `-door`,
/// `-q<slot>` (a request is ready) and `-a<slot>` (its answer is ready).
pub const ENV: &str = "PSXRS_LIFT_SLOTS";
/// The block's first word, and the layout's version after it.
pub const MAGIC: u32 = 0x5458_4c53;
pub const VERSION: u32 = 1;
/// One per guest thread id (`LX_THREADS`).
pub const SLOTS: usize = 256;
pub const HEADER_BYTES: usize = 64;
pub const SLOT_BYTES: usize = 320;
pub const BLOCK_BYTES: usize = HEADER_BYTES + SLOTS * SLOT_BYTES;
/// A slot's `state`.
pub const IDLE: i32 = 0;
pub const REQUEST: i32 = 1;
pub const ANSWER: i32 = 2;
/// A slot's `active`: its thread has made a call, or has ended.
pub const IN_USE: i32 = 1;
pub const RETIRED: i32 = 2;
/// An answer's `kind`.
pub const ERROR: u32 = 0;
pub const INTEGER: u32 = 1;
pub const FLOAT: u32 = 2;
/// Not an answer: the host asks the waiting thread to call a guest function (its address in
/// `value`, its four arguments in the first `integers`) and to post what it returned.
pub const CALL: u32 = 3;
/// The `index` of a thread's post that carries a called function's result (`integers[0]`) and
/// whether it halted (`integers[1]`), rather than an import.
pub const RESULT: u32 = u32::MAX;
/// How long either side spins on the other before it sleeps on the slot's event. A call that is
/// answered within this costs no system call on either side; a thread that waits longer costs
/// nothing more than an event wait.
pub const SPIN_MICROS: u64 = 25;
