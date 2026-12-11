//! **Diagnostic, opt-in** (`PSXRS_DIAG_FAULT_PC=1`): the image's fault guard names only the
//! faulting address, and the image cannot be relinked on macOS. This puts a handler in front of
//! the image's, once the guest is running (the first import), that also names the host program
//! counter and the image symbol it falls in (a lifted guest function is `f_<address>`), then
//! hands the signal on to the image's handler unchanged.

use std::ffi::CStr;
use std::sync::Once;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

const ENV: &str = "PSXRS_DIAG_FAULT_PC";
const DUMP_ENV: &str = "PSXRS_DIAG_FAULT_DUMP";

/// The image's handlers, saved when this one is put in front of them: SIGBUS, then SIGSEGV.
static BEFORE: [AtomicPtr<libc::sigaction>; 2] = [
    AtomicPtr::new(std::ptr::null_mut()),
    AtomicPtr::new(std::ptr::null_mut()),
];
const SIGNALS: [i32; 2] = [libc::SIGBUS, libc::SIGSEGV];

/// Puts the handler in front of the image's, once, when the switch is on.
pub(super) fn arm() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if std::env::var_os(ENV).is_none() {
            return;
        }
        for (index, signal) in SIGNALS.into_iter().enumerate() {
            let before = Box::into_raw(Box::new(zeroed_action()));
            let mut action = zeroed_action();
            action.sa_sigaction = named as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO;
            // SAFETY: both actions are valid for the call; `before` receives the image's.
            if unsafe { libc::sigaction(signal, &action, before) } == 0 {
                BEFORE[index].store(before, Ordering::SeqCst);
            }
        }
    });
}

fn zeroed_action() -> libc::sigaction {
    // SAFETY: an all-zero `sigaction` is a valid value (no handler, no flags, empty mask).
    unsafe { std::mem::zeroed() }
}

/// The host address of guest address 0, once the window is prepared.
pub(super) static GUEST_BASE: AtomicUsize = AtomicUsize::new(0);

/// `PSXRS_DIAG_FAULT_DUMP=<hex address>:<hex bytes>,...`: the guest's quadwords there, printed
/// with the fault (a structure the faulting code read its pointer from).
fn dump_guest() {
    let (base, Ok(list)) = (GUEST_BASE.load(Ordering::SeqCst), std::env::var(DUMP_ENV)) else {
        return;
    };
    let hex = |text: &str| u64::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok();
    for item in list.split(',') {
        let Some((Some(at), Some(bytes))) = item.split_once(':').map(|(a, b)| (hex(a), hex(b)))
        else {
            continue;
        };
        for offset in (0..bytes).step_by(8) {
            let guest = at + offset;
            // SAFETY: a diagnostic on a dying process; the addresses are the developer's, and a
            // bad one faults here as the guest's did.
            let word = unsafe { *((base + guest as usize) as *const u64) };
            eprintln!("diag fault dump {guest:#x}: {word:#x}");
        }
    }
}

/// A host code address as `symbol+offset`, from the loader's tables.
fn named_at(pc: usize) -> String {
    // SAFETY: an all-zero `Dl_info` is a valid value (null names and addresses).
    let mut found: libc::Dl_info = unsafe { std::mem::zeroed() };
    // SAFETY: `found` is writable for the call; dladdr only reads the loader's tables into it.
    let known = unsafe { libc::dladdr(pc as *const libc::c_void, &mut found) } != 0;
    let symbol = match known && !found.dli_sname.is_null() {
        // SAFETY: a non-null `dli_sname` is a nul-terminated name in the loaded image.
        true => unsafe { CStr::from_ptr(found.dli_sname) }
            .to_string_lossy()
            .into_owned(),
        false => "?".to_owned(),
    };
    format!(
        "{pc:#x} {symbol}+{:#x}",
        pc.wrapping_sub(found.dli_saddr as usize)
    )
}

extern "C" fn named(signal: i32, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    // SAFETY: the kernel passes a valid `siginfo_t` and `ucontext_t` to an SA_SIGINFO handler.
    let (address, pc, lr, mut fp) = unsafe {
        let state = (*(*context.cast::<libc::ucontext_t>()).uc_mcontext).__ss;
        let address = (*info).si_addr() as usize;
        (
            address,
            state.__pc as usize,
            state.__lr as usize,
            state.__fp as usize,
        )
    };
    eprintln!(
        "diag fault pc {} address {address:#x} signal {signal}",
        named_at(pc)
    );
    eprintln!("diag fault lr {}", named_at(lr));
    // The frame-pointer chain: each frame holds the caller's frame and its return address.
    for _ in 0..8 {
        if fp == 0 || fp % 8 != 0 {
            break;
        }
        // SAFETY: a diagnostic on a dying process: `fp` is the faulting thread's frame chain,
        // which the arm64 ABI keeps as (previous frame, return address) pairs on its stack.
        let (next, back) = unsafe { (*(fp as *const usize), *((fp + 8) as *const usize)) };
        eprintln!("diag fault frame {}", named_at(back));
        fp = next;
    }
    dump_guest();
    let index = usize::from(signal == libc::SIGSEGV);
    let before = BEFORE[index].load(Ordering::SeqCst);
    if before.is_null() {
        return;
    }
    // SAFETY: `before` is the image's saved action, kept for the life of the process; its
    // handler is an SA_SIGINFO handler (`install_signals` in the image's C).
    unsafe {
        let handler: extern "C" fn(i32, *mut libc::siginfo_t, *mut libc::c_void) =
            std::mem::transmute((*before).sa_sigaction);
        handler(signal, info, context);
    }
}
