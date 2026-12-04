//! The host's mirror of the runner's guest memory (docs/12 F3): the runner maps every commit as a
//! pagefile section and logs it in the tracking block (`lift/runner_c/views.rs`); this process
//! reserves its own guest window as a placeholder and maps the same sections at the same offsets,
//! so a guest read or write is a copy, not a system call. The mirror follows the log whenever its
//! generation moves; a view that is gone from the log is unmapped here. A range that is not wholly
//! mirrored is refused, never touched, so nothing here faults.

use std::collections::{BTreeMap, HashMap};
use std::os::windows::io::AsRawHandle;
use std::sync::{Arc, PoisonError, RwLock};

use windows_sys::Win32::Foundation::{CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows_sys::Win32::System::Memory::{
    MEM_RELEASE, MEM_RESERVE, MEM_RESERVE_PLACEHOLDER, PAGE_NOACCESS, VirtualAlloc2, VirtualFree,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::{LoggedView, TrackBlock};
use crate::constants::guest::WINDOW_SIZE;

#[path = "guest_view_map.rs"]
mod map;

#[derive(Default)]
struct Mirror {
    generation: u64,
    /// Log slot to the view mapped here for it.
    slots: HashMap<usize, LoggedView>,
    /// Address to end of every view mapped here.
    ranges: BTreeMap<u64, u64>,
}

pub struct GuestView {
    base: usize,
    runner: HANDLE,
    block: Arc<TrackBlock>,
    mirror: RwLock<Mirror>,
}

// SAFETY: the window is only touched through bounds-checked copies under the mirror's lock; the
// runner's handle is usable from any thread.
unsafe impl Send for GuestView {}
// SAFETY: as above.
unsafe impl Sync for GuestView {}

impl GuestView {
    /// A mirror of `child`'s guest memory, which `block` logs.
    pub fn open(block: Arc<TrackBlock>, child: &std::process::Child) -> Result<Self, String> {
        let kind = MEM_RESERVE | MEM_RESERVE_PLACEHOLDER;
        // SAFETY: a placeholder reservation of this process, released in `drop`.
        let base = unsafe {
            let none = std::ptr::null_mut();
            VirtualAlloc2(
                none,
                none,
                WINDOW_SIZE as usize,
                kind,
                PAGE_NOACCESS,
                std::ptr::null_mut(),
                0,
            )
        } as usize;
        if base == 0 {
            return Err(format!(
                "VirtualAlloc2 placeholder: {}",
                std::io::Error::last_os_error()
            ));
        }
        let mut runner: HANDLE = std::ptr::null_mut();
        // SAFETY: the child's handle is live for this call and `runner` receives the copy.
        let ok = unsafe {
            let me = GetCurrentProcess();
            DuplicateHandle(
                me,
                child.as_raw_handle(),
                me,
                &mut runner,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        let view = Self {
            base,
            runner,
            block,
            mirror: RwLock::default(),
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(view)
    }

    /// Whether the runner keeps its guest memory as logged sections.
    pub fn active(&self) -> bool {
        self.block.views()
    }

    /// Follows the log when its generation has moved.
    fn follow(&self) {
        let generation = self.block.log_generation();
        let read = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        if read.generation == generation {
            return;
        }
        drop(read);
        let mut mirror = self.mirror.write().unwrap_or_else(PoisonError::into_inner);
        let entries: Vec<_> = (0..self.block.log_count())
            .map(|i| self.block.log_entry(i))
            .collect();
        for (slot, entry) in entries.iter().enumerate() {
            let held = mirror.slots.get(&slot).copied();
            if let Some(held) = held.filter(|held| entry.handle == 0 || entry.serial != held.serial)
            {
                self.unmap(&held);
                mirror.slots.remove(&slot);
                mirror.ranges.remove(&held.address);
            }
        }
        for (slot, entry) in entries.iter().enumerate() {
            if entry.handle != 0 && !mirror.slots.contains_key(&slot) && self.map(entry) {
                mirror.slots.insert(slot, *entry);
                mirror
                    .ranges
                    .insert(entry.address, entry.address + entry.size);
            }
        }
        mirror.generation = generation;
        self.block.log_seen(generation);
    }

    /// Runs `copy` on the mirror's address of `[address, address + length)`, or refuses a range
    /// that is not wholly mirrored.
    fn with<T>(
        &self,
        address: u64,
        length: usize,
        copy: impl FnOnce(*mut u8) -> T,
    ) -> Result<T, String> {
        self.follow();
        let mirror = self.mirror.read().unwrap_or_else(PoisonError::into_inner);
        let end = address
            .checked_add(length as u64)
            .filter(|end| *end <= WINDOW_SIZE);
        let Some(end) = end else {
            return Err("outside the guest window".to_owned());
        };
        let mut at = address;
        while at < end {
            match mirror.ranges.range(..=at).next_back() {
                Some((_, view_end)) if *view_end > at => at = *view_end,
                _ => return Err(format!("{at:#x} has no view (not mapped)")),
            }
        }
        Ok(copy((self.base as u64 + address) as *mut u8))
    }

    pub fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), String> {
        let (target, length) = (bytes.as_mut_ptr(), bytes.len());
        // SAFETY: the range is wholly inside views this mirror holds, checked under its lock,
        // which unmapping here waits for (a view the runner dropped stays mapped here until the
        // mirror follows the log); a byte copy into the caller's buffer.
        self.with(address, length, |from| unsafe {
            std::ptr::copy_nonoverlapping(from, target, length)
        })
    }

    pub fn write(&self, address: u64, bytes: &[u8]) -> Result<(), String> {
        let (source, length) = (bytes.as_ptr(), bytes.len());
        // SAFETY: as in `read`; the mirror's views are read-write whatever the guest's pages allow.
        self.with(address, length, |to| unsafe {
            std::ptr::copy_nonoverlapping(source, to, length)
        })
    }
}

impl Drop for GuestView {
    fn drop(&mut self) {
        let mirror = self
            .mirror
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        let held: Vec<_> = mirror.slots.values().copied().collect();
        held.iter().for_each(|entry| self.unmap(entry));
        // SAFETY: the window reserved in `open` and the runner's handle, released once.
        unsafe {
            VirtualFree(self.base as _, 0, MEM_RELEASE);
            CloseHandle(self.runner);
        }
    }
}
