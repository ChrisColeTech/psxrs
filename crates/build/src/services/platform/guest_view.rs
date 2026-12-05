//! The host's mirror of the runner's guest memory (docs/12 F3): the runner maps every commit as a
//! pagefile section and logs it in the tracking block (`lift/runner_c/views.rs`); this process
//! reserves its own guest window as a placeholder and maps the same sections at the same offsets,
//! so a guest read or write is a copy, not a system call. The mirror follows the log whenever its
//! generation moves; a view that is gone from the log is unmapped here. A range that is not wholly
//! mirrored is refused, never touched, so nothing here faults. The AMM window past the guest
//! window (`os::mapper`) is mirrored in a second placeholder of its own.

use std::collections::{BTreeMap, HashMap};
use std::os::windows::io::AsRawHandle;
use std::sync::{Arc, PoisonError, RwLock};

use windows_sys::Win32::Foundation::{CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::{LoggedView, TrackBlock};
use crate::constants::guest::WINDOW_SIZE;
use os::mapper::AMM_SIZE;

#[path = "guest_view_map.rs"]
mod map;

#[derive(Default)]
struct Mirror {
    generation: u64,
    /// Log slot to the view mapped here for it.
    slots: HashMap<usize, LoggedView>,
    /// Address to end of every view mapped here.
    ranges: BTreeMap<u64, u64>,
    /// Per log slot, its handle and serial when it was last settled here (`UNSETTLED`: never,
    /// or its view could not be mapped).
    marks: Vec<(u64, u64)>,
}

const UNSETTLED: (u64, u64) = (u64::MAX, u64::MAX);

pub struct GuestView {
    base: usize,
    /// The AMM window's mirror (guest `AMM_BASE` here).
    amm: usize,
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
        let base = map::placeholder(WINDOW_SIZE)?;
        let amm = match map::placeholder(AMM_SIZE) {
            Ok(amm) => amm,
            Err(error) => {
                map::release(base, WINDOW_SIZE as usize);
                return Err(error);
            }
        };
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
            amm,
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
        // Only the slots whose handle or serial moved since they were last settled are read
        // whole: reading every entry made each mapping cost as much as all the views there
        // were (GTA VI's 30,000, about 1.5 ms a mapping, so its start-up passed its 30 s watchdog).
        let count = self.block.log_count();
        mirror.marks.resize(count, UNSETTLED);
        let moved: Vec<usize> = (0..count)
            .filter(|slot| mirror.marks[*slot] != self.block.log_mark(*slot))
            .collect();
        let entries: Vec<_> = moved
            .iter()
            .map(|slot| (*slot, self.block.log_entry(*slot)))
            .collect();
        for (slot, entry) in &entries {
            let slot = *slot;
            let held = mirror.slots.get(&slot).copied();
            if let Some(held) = held.filter(|held| entry.handle == 0 || entry.serial != held.serial)
            {
                self.unmap(&held);
                mirror.slots.remove(&slot);
                mirror.ranges.remove(&held.address);
            }
        }
        for (slot, entry) in &entries {
            let slot = *slot;
            if entry.handle != 0 && !mirror.slots.contains_key(&slot) && !self.map(entry) {
                // Not mapped: looked at again at the next follow, as before.
                mirror.marks[slot] = UNSETTLED;
                continue;
            }
            if entry.handle != 0 && !mirror.slots.contains_key(&slot) {
                mirror.slots.insert(slot, *entry);
                mirror
                    .ranges
                    .insert(entry.address, entry.address + entry.size);
            }
            mirror.marks[slot] = (entry.handle, entry.serial);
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
        let Some(host) = self.host(address, length as u64) else {
            return Err("outside the guest window and the AMM window".to_owned());
        };
        let (mut at, end) = (address, address + length as u64);
        while at < end {
            match mirror.ranges.range(..=at).next_back() {
                Some((_, view_end)) if *view_end > at => at = *view_end,
                _ => return Err(format!("{at:#x} has no view (not mapped)")),
            }
        }
        Ok(copy(host as *mut u8))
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
        map::release(self.base, WINDOW_SIZE as usize);
        map::release(self.amm, AMM_SIZE as usize);
        // SAFETY: the runner's handle, closed once.
        unsafe { CloseHandle(self.runner) };
    }
}
