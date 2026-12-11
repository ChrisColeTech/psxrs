//! One run of guest words this process makes itself, for the device tests' guest memory
//! (`os::sections`): on Windows a pagefile section and a view of it, as the runner makes them
//! (docs/12 F3), opened by a copy of its handle; elsewhere page-aligned memory of this process,
//! opened by its pointer, as the single-process runner's window is. The test and the device
//! see the same bytes either way. Only tests compile it.

use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(windows)]
pub(crate) use section::OwnedWords;
#[cfg(not(windows))]
pub(crate) use window::OwnedWords;

fn fill(words: &[AtomicU32], word: u32) {
    if word != 0 {
        words
            .iter()
            .for_each(|it| it.store(word, Ordering::Relaxed));
    }
}

#[cfg(windows)]
mod section {
    use std::sync::atomic::AtomicU32;

    use windows_sys::Win32::Foundation::{
        CloseHandle, DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
        PAGE_READWRITE, SEC_COMMIT, UnmapViewOfFile,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    /// Views are made in 64 KiB steps, as the system maps them.
    const STEP: u64 = 0x1_0000;

    pub(crate) struct OwnedWords {
        handle: usize,
        view: usize,
        count: usize,
    }

    impl OwnedWords {
        /// `bytes` of memory (to the next 64 KiB), every word of it `word`.
        pub fn new(bytes: u64, word: u32) -> Result<Self, String> {
            let size = bytes.max(1).next_multiple_of(STEP);
            let (high, low) = ((size >> 32) as u32, size as u32);
            // SAFETY: a new pagefile section and a view of all of it in this process; both
            // are released in `drop`.
            let (handle, view) = unsafe {
                let protection = PAGE_READWRITE | SEC_COMMIT;
                let (none, unnamed) = (std::ptr::null(), std::ptr::null());
                let handle =
                    CreateFileMappingW(INVALID_HANDLE_VALUE, none, protection, high, low, unnamed);
                if handle.is_null() {
                    return Err(std::io::Error::last_os_error().to_string());
                }
                let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size as usize).Value;
                if view.is_null() {
                    let error = std::io::Error::last_os_error().to_string();
                    CloseHandle(handle);
                    return Err(error);
                }
                (handle as usize, view as usize)
            };
            let made = Self {
                handle,
                view,
                count: (size / 4) as usize,
            };
            super::fill(made.words(), word);
            Ok(made)
        }

        pub fn words(&self) -> &[AtomicU32] {
            // SAFETY: the view holds `count` words, is aligned to 64 KiB, started as zeros
            // and lives until `drop`; a device that imported the section writes them too,
            // which is why they are only ever read and written as atomics.
            unsafe { std::slice::from_raw_parts(self.view as *const AtomicU32, self.count) }
        }

        /// What `GuestSections::open` answers for a view of these words: a copy of the
        /// section's handle, which the caller closes.
        pub fn open(&self) -> Result<u64, String> {
            let mut copy: HANDLE = std::ptr::null_mut();
            // SAFETY: a live handle of this process, copied for the caller, who closes the
            // copy.
            let copied = unsafe {
                let me = GetCurrentProcess();
                let source = self.handle as HANDLE;
                DuplicateHandle(me, source, me, &mut copy, 0, 0, DUPLICATE_SAME_ACCESS)
            };
            match copied {
                0 => Err(std::io::Error::last_os_error().to_string()),
                _ => Ok(copy as usize as u64),
            }
        }
    }

    impl Drop for OwnedWords {
        fn drop(&mut self) {
            // SAFETY: the view and handle `new` made, released once.
            unsafe {
                UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                    Value: self.view as _,
                });
                CloseHandle(self.handle as HANDLE);
            }
        }
    }
}

#[cfg(not(windows))]
mod window {
    use std::sync::atomic::AtomicU32;

    /// The largest page of the systems the tests run on (Apple silicon's).
    const PAGE: usize = 0x4000;

    pub(crate) struct OwnedWords {
        held: Vec<AtomicU32>,
        first: usize,
    }

    impl OwnedWords {
        /// `bytes` of memory from a page's start, every word of it `word`.
        pub fn new(bytes: u64, word: u32) -> Result<Self, String> {
            let bytes = usize::try_from(bytes).map_err(|error| error.to_string())?;
            let count = bytes.max(1).div_ceil(4) + PAGE / 4;
            let held: Vec<_> = (0..count).map(|_| AtomicU32::new(0)).collect();
            let start = held.as_ptr() as usize;
            let first = (start.next_multiple_of(PAGE) - start) / 4;
            let made = Self { held, first };
            super::fill(made.words(), word);
            Ok(made)
        }

        pub fn words(&self) -> &[AtomicU32] {
            &self.held[self.first..]
        }

        /// What `GuestSections::open` answers for a view of these words: their pointer, the
        /// memory being this process's already.
        pub fn open(&self) -> Result<u64, String> {
            Ok(self.words().as_ptr() as u64)
        }
    }
}
