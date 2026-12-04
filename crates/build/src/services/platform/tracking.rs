//! The host's side of push-model write tracking (`constants/track.rs`): the shared block that
//! says per guest page whether the runner's page is armed or plain, its stripe locks, and the
//! protection changes the host makes in the runner (`VirtualProtectEx`). The policy (what to arm,
//! in which order) is `lift_protocol/write_watch_push.rs`; this is the memory and the calls.

use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_PROTECTION_FLAGS, PAGE_READONLY, PAGE_READWRITE, UnmapViewOfFile, VirtualProtectEx,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::constants::guest::WATCH_PAGE;
use crate::constants::track as words;

/// How long the host waits for a stripe lock before it gives up on the step (the runner died
/// holding it, or is stopped in a debugger); the step then leaves its pages unarmed.
const LOCK_PATIENCE: Duration = Duration::from_secs(2);

pub struct TrackBlock {
    view: *mut u8,
    mapping: HANDLE,
    process: HANDLE,
    name: String,
}

// SAFETY: the shared words are only used atomically; the handles are usable from any thread.
unsafe impl Send for TrackBlock {}
// SAFETY: as above.
unsafe impl Sync for TrackBlock {}

impl TrackBlock {
    /// A new zeroed block under `name` (nothing armed, nothing plain, no lock held).
    pub fn create(name: &str) -> Result<Self, String> {
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a paging-file-backed section (under 4 GiB) with a terminated name.
        let mapping = unsafe {
            let none = std::ptr::null();
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                none,
                PAGE_READWRITE,
                0,
                words::BLOCK_BYTES as u32,
                wide.as_ptr(),
            )
        };
        if mapping.is_null() {
            let error = std::io::Error::last_os_error();
            return Err(format!("CreateFileMapping {name}: {error}"));
        }
        // SAFETY: the whole section, read-write; checked below.
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) }
            .Value
            .cast();
        let process = std::ptr::null_mut();
        let block = Self {
            view,
            mapping,
            process,
            name: name.to_owned(),
        };
        if block.view.is_null() {
            let error = std::io::Error::last_os_error();
            return Err(format!("MapViewOfFile {name}: {error}"));
        }
        Ok(block)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Keeps a handle to the runner, whose pages `protect` changes.
    pub fn attach(&mut self, child: &std::process::Child) -> Result<(), String> {
        let mut handle: HANDLE = std::ptr::null_mut();
        // SAFETY: the child's handle is live for this call and `handle` receives the copy.
        let ok = unsafe {
            let me = GetCurrentProcess();
            let source = child.as_raw_handle();
            DuplicateHandle(me, source, me, &mut handle, 0, 0, DUPLICATE_SAME_ACCESS)
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        self.process = handle;
        Ok(())
    }

    pub(super) fn word64(&self, offset: usize) -> &AtomicU64 {
        debug_assert!(offset + 8 <= words::BLOCK_BYTES && offset.is_multiple_of(8));
        // SAFETY: inside the mapped block, 8-aligned (the view is page-aligned); shared words
        // are only accessed atomically, by both processes.
        unsafe { &*self.view.add(offset).cast::<AtomicU64>() }
    }

    fn lock_word(&self, stripe: u64) -> &AtomicU32 {
        let offset = words::LOCKS + (stripe.min(words::STRIPES - 1) as usize) * 4;
        // SAFETY: inside the lock array of the mapped block, 4-aligned, only used atomically.
        unsafe { &*self.view.add(offset).cast::<AtomicU32>() }
    }

    /// Whether the runner has mapped the block and installed its handler.
    pub fn ready(&self) -> bool {
        self.word64(0).load(Ordering::Acquire) == words::READY
    }

    /// The writes the runner's handler has taken so far.
    pub fn faults(&self) -> u64 {
        self.word64(words::FAULTS).load(Ordering::Relaxed)
    }

    /// Takes a stripe's lock; false when it stayed held for `LOCK_PATIENCE`.
    pub fn lock(&self, stripe: u64) -> bool {
        let word = self.lock_word(stripe);
        let start = Instant::now();
        let mut spins = 0u32;
        while word
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            spins += 1;
            if spins.is_multiple_of(64) {
                if start.elapsed() > LOCK_PATIENCE {
                    return false;
                }
                std::thread::yield_now();
            }
            std::hint::spin_loop();
        }
        true
    }

    pub fn unlock(&self, stripe: u64) {
        self.lock_word(stripe).store(0, Ordering::Release);
    }

    fn bit(&self, map: usize, page: u64) -> (&AtomicU64, u64) {
        let page = page.min(words::PAGES - 1);
        (
            self.word64(map + (page / 64) as usize * 8),
            1 << (page % 64),
        )
    }

    /// A page's bit in `map` (`words::ARMED` or `words::PLAIN`).
    pub fn page_bit(&self, map: usize, page: u64) -> bool {
        let (word, mask) = self.bit(map, page);
        word.load(Ordering::Acquire) & mask != 0
    }

    pub fn set_page_bit(&self, map: usize, page: u64, on: bool) {
        let (word, mask) = self.bit(map, page);
        match on {
            true => word.fetch_or(mask, Ordering::AcqRel),
            false => word.fetch_and(!mask, Ordering::AcqRel),
        };
    }

    /// Makes `count` runner pages from guest page `page` read-only, or read-write again; `base`
    /// is the runner's address of guest address 0. False when the system refused (a page not
    /// committed, say).
    pub fn protect(&self, base: u64, page: u64, count: u64, writable: bool) -> bool {
        if self.process.is_null() {
            return false;
        }
        let to = if writable {
            PAGE_READWRITE
        } else {
            PAGE_READONLY
        };
        let address = base + page * WATCH_PAGE;
        let mut old: PAGE_PROTECTION_FLAGS = 0;
        let size = (count * WATCH_PAGE) as usize;
        // SAFETY: a range of the runner's guest window; the kernel checks it.
        unsafe { VirtualProtectEx(self.process, address as _, size, to, &mut old) != 0 }
    }
}

impl Drop for TrackBlock {
    fn drop(&mut self) {
        // SAFETY: the view and handles were made in `create`/`attach` and are released once.
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.view.cast(),
            });
            CloseHandle(self.mapping);
            if !self.process.is_null() {
                CloseHandle(self.process);
            }
        }
    }
}
