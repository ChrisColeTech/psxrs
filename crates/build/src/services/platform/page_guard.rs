//! The macOS write tracker's page protection (docs/13 §3.3 "Dirty pages": the docs/12 F2 push
//! model of `lift/runner_c/track.rs`, in one process). Per 16 KiB guest page, two bits: **plain**
//! (committed read-write by the guest, so it may be armed) and **armed** (made read-only after a
//! look, so its first write faults into `fault` here, which makes it writable again and clears
//! the bit, and the write goes on). A page's bits and protection change only under its stripe's
//! lock, which is never held across anything that writes guest memory. A fault this does not own
//! (outside the window, or a page neither armed nor plain) goes on to the handler that was there
//! before (the image's guard) unchanged. The policy is `cli/lift_run/single_process/access/
//! track.rs`.

mod fault;
mod writes;

use std::sync::atomic::{AtomicU64, Ordering};

use crate::constants::track::{GUARD_PAGE_SHIFT, GUARD_STRIPE_PAGES};

/// One bit per page, zeroed by the allocator's untouched pages until used.
struct Bits(Box<[AtomicU64]>);

impl Bits {
    fn new(pages: u64) -> Self {
        let words = vec![0u64; pages.div_ceil(64) as usize].into_boxed_slice();
        // SAFETY: `AtomicU64` has the size, alignment and bit validity of `u64`; the box is
        // moved, not copied, so its (lazily zeroed) pages are not touched here.
        Self(unsafe { Box::from_raw(Box::into_raw(words) as *mut [AtomicU64]) })
    }

    fn get(&self, page: u64) -> bool {
        let word = self.0.get((page / 64) as usize);
        word.is_some_and(|word| word.load(Ordering::Acquire) >> (page % 64) & 1 != 0)
    }

    fn set(&self, page: u64, on: bool) {
        let Some(word) = self.0.get((page / 64) as usize) else {
            return;
        };
        match on {
            true => word.fetch_or(1 << (page % 64), Ordering::AcqRel),
            false => word.fetch_and(!(1 << (page % 64)), Ordering::AcqRel),
        };
    }
}

/// The window's bits and stripe locks (`install`).
pub struct Guard {
    base: usize,
    pages: u64,
    armed: Bits,
    plain: Bits,
    /// Per 64 pages, how often a page was disarmed or written by the device (`writes.rs`).
    blocks: writes::Blocks,
    /// Per stripe: 0, or the holding thread's `pthread_self`.
    locks: Box<[AtomicU64]>,
    faults: AtomicU64,
}

impl Guard {
    /// Guards the window of `bound` bytes at host address `base`: its handler goes in front
    /// of the image's (call after `lx_guest_prepare`, which installs that one). The guard
    /// lives as long as the process.
    pub fn install(base: usize, bound: u64) -> Result<&'static Guard, String> {
        let pages = bound >> GUARD_PAGE_SHIFT;
        let stripes = pages.div_ceil(GUARD_STRIPE_PAGES) as usize;
        let guard = Box::leak(Box::new(Guard {
            base,
            pages,
            armed: Bits::new(pages),
            plain: Bits::new(pages),
            blocks: writes::Blocks::new(pages),
            locks: (0..stripes).map(|_| AtomicU64::new(0)).collect(),
            faults: AtomicU64::new(0),
        }));
        fault::install(guard)?;
        Ok(guard)
    }

    /// The pages of the window.
    pub fn pages(&self) -> u64 {
        self.pages
    }

    /// Writes the handler has taken so far.
    pub fn faults(&self) -> u64 {
        self.faults.load(Ordering::Relaxed)
    }

    pub fn armed(&self, page: u64) -> bool {
        self.armed.get(page)
    }

    pub fn plain(&self, page: u64) -> bool {
        self.plain.get(page)
    }

    /// Arms the plain pages of `count` from `first` that are not armed; answers how many.
    pub fn arm(&self, first: u64, count: u64) -> u64 {
        let mut armed = 0;
        self.each_stripe(first, count, |guard, pages| {
            let wanted = |page: u64| guard.plain(page) && !guard.armed(page);
            for (start, run) in runs(pages, wanted) {
                if guard.protect(start, run, libc::PROT_READ) {
                    (start..start + run).for_each(|page| guard.armed.set(page, true));
                    armed += run;
                }
            }
        });
        armed
    }

    /// Makes the armed pages of `count` from `first` writable again (the device imports
    /// them, or their mapping changes); they are reported written at their next look.
    pub fn disarm(&self, first: u64, count: u64) {
        self.each_stripe(first, count, |guard, pages| guard.disarm_held(pages));
    }

    /// Says whether `count` pages from `first` are plain, disarming them first.
    pub fn set_plain(&self, first: u64, count: u64, plain: bool) {
        self.each_stripe(first, count, |guard, pages| {
            guard.disarm_held(pages.clone());
            pages.for_each(|page| guard.plain.set(page, plain));
        });
    }

    fn disarm_held(&self, pages: std::ops::Range<u64>) {
        for (start, run) in runs(pages, |page| self.armed(page)) {
            if self.protect(start, run, libc::PROT_READ | libc::PROT_WRITE) {
                (start..start + run).for_each(|page| self.disarmed(page));
            }
        }
    }

    /// Runs `work` on each stripe's part of the pages, with the stripe's lock held.
    fn each_stripe(
        &self,
        first: u64,
        count: u64,
        mut work: impl FnMut(&Self, std::ops::Range<u64>),
    ) {
        let end = first.saturating_add(count).min(self.pages);
        let mut page = first;
        while page < end {
            let stripe = page / GUARD_STRIPE_PAGES;
            let stop = ((stripe + 1) * GUARD_STRIPE_PAGES).min(end);
            if self.lock(stripe) {
                work(self, page..stop);
                self.unlock(stripe);
            }
            page = stop;
        }
    }

    /// Takes a stripe's lock; false when this thread already holds it.
    fn lock(&self, stripe: u64) -> bool {
        let Some(word) = self.locks.get(stripe as usize) else {
            return false;
        };
        // SAFETY: `pthread_self` has no preconditions and is async-signal-safe in practice.
        let me = unsafe { libc::pthread_self() } as u64;
        loop {
            match word.compare_exchange(0, me, Ordering::Acquire, Ordering::Relaxed) {
                Ok(_) => return true,
                Err(holder) if holder == me => return false,
                Err(_) => std::hint::spin_loop(),
            }
        }
    }

    fn unlock(&self, stripe: u64) {
        if let Some(word) = self.locks.get(stripe as usize) {
            word.store(0, Ordering::Release);
        }
    }

    /// Changes the protection of `count` pages from `first`; false when the system refused.
    fn protect(&self, first: u64, count: u64, protection: i32) -> bool {
        let address = self.base + ((first as usize) << GUARD_PAGE_SHIFT);
        let bytes = (count as usize) << GUARD_PAGE_SHIFT;
        // SAFETY: the pages are inside the guest window this guard was made for, which the
        // image reserved for the life of the process; only their protection changes.
        unsafe { libc::mprotect(address as *mut libc::c_void, bytes, protection) == 0 }
    }
}

/// The runs of consecutive pages of `pages` that `wanted` holds for: (first, count).
fn runs(pages: std::ops::Range<u64>, wanted: impl Fn(u64) -> bool) -> Vec<(u64, u64)> {
    let mut found: Vec<(u64, u64)> = Vec::new();
    for page in pages.filter(|page| wanted(*page)) {
        match found.last_mut() {
            Some((start, count)) if *start + *count == page => *count += 1,
            _ => found.push((page, 1)),
        }
    }
    found
}

#[cfg(test)]
#[path = "tests/page_guard.rs"]
mod tests;
