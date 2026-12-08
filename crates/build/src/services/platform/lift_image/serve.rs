//! The image's one way up into the player: `LxHost.host_import`, which the image calls for every
//! import on the guest thread that made it, and the run's `Serve` that answers it.

use std::sync::{Mutex, PoisonError};

type HostImport = unsafe extern "C" fn(
    u32,
    u64,
    u64,
    *const u64,
    *const u64,
    *const u64,
    u64,
    *mut u64,
    *mut i32,
) -> i32;

/// `LxHost`: the one function pointer the image calls for every import.
#[repr(C)]
pub(super) struct LxHost {
    host_import: HostImport,
}

/// One import as the image hands it up: the six integer registers, eight vector registers (two
/// words each), four stack words, the thread pointer and the guest thread's id.
pub struct ImportCall<'a> {
    pub index: u32,
    pub thread: u64,
    pub caller: u64,
    pub integers: &'a [u64; 6],
    pub vectors: &'a [u64; 16],
    pub stack: &'a [u64; 4],
    pub fs_base: u64,
}

/// An import's answer: the value and whether it is an integer (else a float's bits), or `None`
/// to end the run.
pub type Serve = fn(&ImportCall<'_>) -> Option<(u64, bool)>;

/// The run's import answer. One run at a time in this process.
static SERVE: Mutex<Option<Serve>> = Mutex::new(None);

/// Sets (or, with `None`, clears) the run's answer; the `LxHost` to pass the image.
pub(super) fn install(serve: Option<Serve>) -> LxHost {
    *SERVE.lock().unwrap_or_else(PoisonError::into_inner) = serve;
    LxHost { host_import }
}

/// The image's import callback: the run's `Serve` on the calling guest thread. 0 continues the
/// guest; 1 ends the run.
unsafe extern "C" fn host_import(
    index: u32,
    thread: u64,
    caller: u64,
    integers: *const u64,
    vectors: *const u64,
    stack: *const u64,
    fs_base: u64,
    value: *mut u64,
    integer: *mut i32,
) -> i32 {
    // The guard is dropped here: imports on other guest threads run at the same time.
    let serve = *SERVE.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: the image passes arrays of 6, 16 and 4 words that live for the whole call.
    let call = unsafe {
        ImportCall {
            index,
            thread,
            caller,
            integers: &*integers.cast::<[u64; 6]>(),
            vectors: &*vectors.cast::<[u64; 16]>(),
            stack: &*stack.cast::<[u64; 4]>(),
            fs_base,
        }
    };
    let answer = serve.and_then(|serve| serve(&call));
    let (word, is_integer, code) = match answer {
        Some((word, is_integer)) => (word, is_integer, 0),
        None => (0, true, 1),
    };
    // SAFETY: the image passes both out-pointers for this one call and reads them after it.
    unsafe {
        *value = word;
        *integer = i32::from(is_integer);
    }
    code
}
