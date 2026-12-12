//! `page_guard.rs`'s signal handler, in front of the image's for SIGBUS and SIGSEGV (macOS
//! raises SIGBUS for a write to a read-only page, docs/13 §0.2). It takes a write to an armed
//! page: under the page's stripe lock the page is made writable and disarmed, and the write
//! goes on. A plain page that is not armed may still fault once (another thread disarmed it
//! after this write faulted); it is made writable, as a plain page is. Anything else goes on to
//! the handler that was there before, unchanged, or to the default action.

use std::sync::Once;
use std::sync::atomic::{AtomicPtr, Ordering};

use super::Guard;
use crate::constants::track::{GUARD_PAGE_SHIFT, GUARD_STRIPE_PAGES};

/// The guard faults are taken for (the last one installed).
static ACTIVE: AtomicPtr<Guard> = AtomicPtr::new(std::ptr::null_mut());
/// The handlers this one went in front of: SIGBUS, then SIGSEGV.
static BEFORE: [AtomicPtr<libc::sigaction>; 2] = [
    AtomicPtr::new(std::ptr::null_mut()),
    AtomicPtr::new(std::ptr::null_mut()),
];
const SIGNALS: [i32; 2] = [libc::SIGBUS, libc::SIGSEGV];

/// Makes `guard` the one faults are taken for, and puts the handler in front, once.
pub(super) fn install(guard: &'static Guard) -> Result<(), String> {
    ACTIVE.store(std::ptr::from_ref(guard).cast_mut(), Ordering::Release);
    static ONCE: Once = Once::new();
    let mut failed = None;
    ONCE.call_once(|| {
        for (index, signal) in SIGNALS.into_iter().enumerate() {
            let before = Box::into_raw(Box::new(zeroed_action()));
            let mut action = zeroed_action();
            action.sa_sigaction = fault as *const () as usize;
            action.sa_flags = libc::SA_SIGINFO;
            // SAFETY: both actions are valid for the call; `before` receives the one there.
            match unsafe { libc::sigaction(signal, &action, before) } {
                0 => BEFORE[index].store(before, Ordering::Release),
                _ => failed = Some(std::io::Error::last_os_error()),
            }
        }
    });
    match failed {
        Some(error) => Err(format!("the write tracker's fault handler: {error}")),
        None => Ok(()),
    }
}

fn zeroed_action() -> libc::sigaction {
    // SAFETY: an all-zero `sigaction` is a valid value (no handler, no flags, empty mask).
    unsafe { std::mem::zeroed() }
}

impl Guard {
    /// Whether the fault at host `address` was a write to a page this guard armed (now
    /// writable again), or to a plain page (writable again).
    fn take(&self, address: usize) -> bool {
        let Some(offset) = address.checked_sub(self.base) else {
            return false;
        };
        let page = (offset >> GUARD_PAGE_SHIFT) as u64;
        let stripe = page / GUARD_STRIPE_PAGES;
        if page >= self.pages || !self.lock(stripe) {
            return false;
        }
        let writable = libc::PROT_READ | libc::PROT_WRITE;
        let taken = match (self.armed(page), self.plain(page)) {
            (true, _) => {
                let made = self.protect(page, 1, writable);
                if made {
                    // Before the write goes on: its block's count moves (`writes.rs`).
                    self.disarmed(page);
                    self.faults.fetch_add(1, Ordering::Relaxed);
                }
                made
            }
            (false, true) => self.protect(page, 1, writable),
            (false, false) => false,
        };
        self.unlock(stripe);
        taken
    }
}

extern "C" fn fault(signal: i32, info: *mut libc::siginfo_t, context: *mut libc::c_void) {
    // SAFETY: the kernel passes a valid `siginfo_t` to an SA_SIGINFO handler.
    let address = unsafe { (*info).si_addr() } as usize;
    // SAFETY: a non-null `ACTIVE` is a guard leaked by `Guard::install`, alive for good.
    let guard = unsafe { ACTIVE.load(Ordering::Acquire).as_ref() };
    if guard.is_some_and(|guard| guard.take(address)) {
        return;
    }
    let index = usize::from(signal == libc::SIGSEGV);
    // SAFETY: a non-null saved action was leaked by `install` and is never freed.
    let before = unsafe { BEFORE[index].load(Ordering::Acquire).as_ref() };
    let handler = before.map_or(libc::SIG_DFL, |before| before.sa_sigaction);
    match before {
        Some(before) if handler > libc::SIG_IGN && before.sa_flags & libc::SA_SIGINFO != 0 => {
            // SAFETY: an SA_SIGINFO action's handler takes these three arguments.
            let handler: extern "C" fn(i32, *mut libc::siginfo_t, *mut libc::c_void) =
                unsafe { std::mem::transmute(handler) };
            handler(signal, info, context);
        }
        Some(_) if handler > libc::SIG_IGN => {
            // SAFETY: a plain action's handler takes the signal number.
            let handler: extern "C" fn(i32) = unsafe { std::mem::transmute(handler) };
            handler(signal);
        }
        // The default action, when the faulting instruction runs again.
        // SAFETY: restoring the default action has no preconditions.
        _ => unsafe {
            libc::signal(signal, libc::SIG_DFL);
        },
    }
}
