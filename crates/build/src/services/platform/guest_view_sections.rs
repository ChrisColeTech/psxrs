//! The mirror's sections, for a device that maps and imports them itself to read guest memory
//! by address (`os::sections`, docs/waves/RDNA.md batch 12). The device maps its own view of
//! each, from a copy of the runner's handle, so the mirror's unmapping never reaches it.

use std::sync::PoisonError;

use os::sections::{GuestSection, GuestSections};
use windows_sys::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::{GuestView, LoggedView};
use crate::constants::{guest::WATCH_PAGE, track};

fn section(view: &LoggedView) -> GuestSection {
    GuestSection {
        address: view.address,
        size: view.size,
        offset: view.offset,
        serial: view.serial,
    }
}

struct Stripe<'a>(&'a super::TrackBlock, u64);

impl Drop for Stripe<'_> {
    fn drop(&mut self) {
        self.0.unlock(self.1);
    }
}

impl GuestView {
    /// Diagnostic sample, not a lease. Do not follow the log or acquire the runner stripe.
    pub(crate) fn release_snapshot(&self, at: u64) -> &'static str {
        let page = at / WATCH_PAGE;
        if page >= track::PAGES || !self.block.ready() {
            return "untracked";
        }
        let stripe = page / track::STRIPE_PAGES;
        if self.block.busy(stripe) {
            return "stripe-busy";
        }
        let Ok(mirror) = self.mirror.try_read() else {
            return "mirror-busy";
        };
        let mapped = self.block.page_bit(track::MAPPED, page);
        let plain = self.block.page_bit(track::PLAIN, page);
        let covered = mirror
            .ranges
            .range(..=at)
            .next_back()
            .is_some_and(|(_, end)| at + 4 <= *end);
        if self.block.busy(stripe) || mirror.generation != self.block.log_generation() {
            "changing"
        } else if !mapped {
            "unmapped"
        } else if !plain {
            "protected"
        } else if !covered || self.host(at, 4).is_none() {
            "no-section"
        } else {
            "eligible"
        }
    }

    /// The runner marks a committed, writable page plain even while the watch arms it.
    /// Check both bits under the same stripe used by runner commit, protect and unmap.
    /// No such proof outside the tracked window or when tracking failed.
    fn writable_page(&self, at: u64) -> Option<Stripe<'_>> {
        let page = at / WATCH_PAGE;
        let stripe = page / track::STRIPE_PAGES;
        if page >= track::PAGES || !self.block.ready() || !self.block.lock(stripe) {
            return None;
        }
        let held = Stripe(&self.block, stripe);
        let mapped = self.block.page_bit(track::MAPPED, page);
        (mapped && self.block.page_bit(track::PLAIN, page)).then_some(held)
    }

    pub(crate) fn section_at(&self, at: u64) -> Option<GuestSection> {
        let _held = self.writable_page(at)?;
        self.follow();
        let mirror = self.mirror.read().ok()?;
        let (&start, &end) = mirror.ranges.range(..=at).next_back()?;
        if at >= end {
            return None;
        }
        mirror
            .slots
            .values()
            .find(|v| v.address == start)
            .map(section)
    }

    /// The caller orders runner mapping changes and guest permissions. Check the identity
    /// again under the mirror lock so the final store cannot follow a replacement.
    pub(crate) fn publish(&self, at: u64, expected: GuestSection, word: u32) -> Result<(), String> {
        use std::sync::atomic::{AtomicU32, Ordering};

        let _held = self.writable_page(at).ok_or("no writable release page")?;
        self.follow();
        let mirror = self.mirror.read().map_err(|_| "mirror lock failed")?;
        let live = mirror.slots.values().any(|view| section(view) == expected);
        let end = expected.address.checked_add(expected.size);
        let covered = at >= expected.address
            && at
                .checked_add(4)
                .zip(end)
                .is_some_and(|(to, limit)| to <= limit);
        if !live || !covered || !at.is_multiple_of(4) {
            return Err(format!("release view changed at {at:#x}"));
        }
        let host = self.host(at, 4).ok_or("release outside guest windows")?;
        // SAFETY: the aligned dword lies in this live read-write section, held against
        // unmapping until the store ends. The runner polls the same shared word.
        unsafe { AtomicU32::from_ptr(host as *mut u32) }.store(word, Ordering::Release);
        Ok(())
    }
}

impl GuestSections for GuestView {
    fn generation(&self) -> u64 {
        self.follow();
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        mirror.generation
    }

    fn live(&self) -> Vec<GuestSection> {
        self.follow();
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        let mut live: Vec<GuestSection> = mirror.slots.values().map(section).collect();
        live.sort_by_key(|section| section.address);
        live
    }

    fn open(&self, wanted: &GuestSection) -> Result<u64, String> {
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        let found = mirror.slots.values().find(|view| section(view) == *wanted);
        let Some(view) = found else {
            return Err(format!(
                "the view at {:#x} is no longer live",
                wanted.address
            ));
        };
        let mut copy: HANDLE = std::ptr::null_mut();
        // SAFETY: the runner keeps a live view's handle open until this process has said it saw
        // the view die, which takes the mirror's write lock, held off by the read lock here.
        let copied = unsafe {
            let (me, source) = (GetCurrentProcess(), view.handle as usize as HANDLE);
            DuplicateHandle(
                self.runner,
                source,
                me,
                &mut copy,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        match copied {
            0 => Err(format!(
                "DuplicateHandle: {}",
                std::io::Error::last_os_error()
            )),
            _ => Ok(copy as usize as u64),
        }
    }
}
