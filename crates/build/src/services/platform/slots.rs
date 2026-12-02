//! The host's side of the import slots (`constants::slots`): a named block of shared memory and
//! two auto-reset events per slot, made before the image starts. The image opens them by name.
//! Each side spins for a bounded time on the other before it sleeps on an event, and announces
//! its sleep in the slot first (`host_waits`, `guest_waits`), so a signal is sent only to a
//! sleeper and none is lost: each side stores its own word and then reads the other's, both
//! sequentially consistent.

#[cfg(windows)]
mod windows {
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Memory::{
        CreateFileMappingW, FILE_MAP_ALL_ACCESS, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
        PAGE_READWRITE, UnmapViewOfFile,
    };
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

    use crate::constants::slots as words;

    /// One import call, as the guest wrote it into its slot.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct SlotRequest {
        pub request: u64,
        pub thread: u64,
        pub index: u32,
        pub caller: u64,
        pub integers: [u64; 6],
        pub xmm: [u128; 8],
        pub stack: [u64; 4],
        pub thread_pointer: u64,
    }

    pub struct Slots {
        view: *mut u8,
        mapping: HANDLE,
        door: HANDLE,
        requests: Vec<HANDLE>,
        answers: Vec<HANDLE>,
    }

    // SAFETY: the view and the handles are shared by design; every shared word is reached
    // through an atomic, and a slot's other fields only by its own two parties in turn.
    unsafe impl Send for Slots {}
    // SAFETY: as above.
    unsafe impl Sync for Slots {}

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().chain([0]).collect()
    }

    fn event(name: &str) -> Result<HANDLE, String> {
        // SAFETY: an auto-reset event, not set, with a NUL-terminated name.
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(name).as_ptr()) };
        if handle.is_null() {
            return Err(format!("CreateEvent {name}: {}", std::io::Error::last_os_error()));
        }
        Ok(handle)
    }

    impl Slots {
        /// Makes the block and its events under `name`.
        pub fn create(name: &str) -> Result<Self, String> {
            let size = words::BLOCK_BYTES as u32;
            // SAFETY: a paging-file-backed section of `size` bytes, read-write, named.
            let mapping = unsafe {
                let name = wide(name);
                CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0,
                    size, name.as_ptr())
            };
            if mapping.is_null() {
                return Err(format!("CreateFileMapping {name}: {}", std::io::Error::last_os_error()));
            }
            // SAFETY: the whole section, read-write; checked below.
            let view = unsafe { MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, 0) };
            let mut slots = Self {
                view: view.Value.cast(),
                mapping,
                door: std::ptr::null_mut(),
                requests: Vec::new(),
                answers: Vec::new(),
            };
            if slots.view.is_null() {
                return Err(format!("MapViewOfFile {name}: {}", std::io::Error::last_os_error()));
            }
            slots.door = event(&format!("{name}-door"))?;
            for slot in 0..words::SLOTS {
                slots.requests.push(event(&format!("{name}-q{slot}"))?);
                slots.answers.push(event(&format!("{name}-a{slot}"))?);
            }
            // SAFETY: the view is at least the header long and is ours alone until the image
            // starts; a new section is zeroed.
            unsafe {
                slots.view.cast::<u32>().write(words::MAGIC);
                slots.view.cast::<u32>().add(1).write(words::VERSION);
            }
            Ok(slots)
        }

        fn word(&self, at: usize) -> &AtomicI32 {
            // SAFETY: `at` is inside the block and 4-aligned (the layout's offsets); the view
            // lives as long as `self`.
            unsafe { &*self.view.add(at).cast::<AtomicI32>() }
        }

        fn slot_word(&self, slot: usize, at: usize) -> &AtomicI32 {
            self.word(words::HEADER_BYTES + slot * words::SLOT_BYTES + at)
        }

        fn read(&self, slot: usize, at: usize) -> u64 {
            let at = words::HEADER_BYTES + slot * words::SLOT_BYTES + at;
            // SAFETY: inside the block, 8-aligned; read after the state's acquire.
            unsafe { self.view.add(at).cast::<u64>().read_volatile() }
        }

        fn write(&self, slot: usize, at: usize, value: u64) {
            let at = words::HEADER_BYTES + slot * words::SLOT_BYTES + at;
            // SAFETY: inside the block, 8-aligned; published by the state's store after it.
            unsafe { self.view.add(at).cast::<u64>().write_volatile(value) }
        }

        /// Ends every wait: the run is over.
        pub fn stop(&self) {
            self.word(8).store(1, Ordering::SeqCst);
            for event in self.requests.iter().chain([&self.door]) {
                // SAFETY: a live event.
                unsafe { SetEvent(*event) };
            }
        }

        pub fn stopped(&self) -> bool {
            self.word(8).load(Ordering::SeqCst) != 0
        }

        /// The slot's `active` word.
        pub fn active(&self, slot: usize) -> i32 {
            self.slot_word(slot, 12).load(Ordering::SeqCst)
        }

        /// Waits until a thread may have started using its slot, or `millis` pass.
        pub fn wait_door(&self, millis: u32) {
            // SAFETY: a live event.
            unsafe { WaitForSingleObject(self.door, millis) };
        }

        /// Slot `slot`'s next request: after spinning up to `spin`, sleeps on its event. `None`
        /// when the run stops or the slot's thread has ended.
        pub fn next_request(&self, slot: usize, spin: Duration) -> Option<SlotRequest> {
            let (state, waits) = (self.slot_word(slot, 0), self.slot_word(slot, 4));
            let start = Instant::now();
            loop {
                if self.stopped() || self.active(slot) == words::RETIRED {
                    return None;
                }
                if state.load(Ordering::Acquire) == words::REQUEST {
                    return Some(self.request(slot));
                }
                if start.elapsed() < spin {
                    std::hint::spin_loop();
                    continue;
                }
                waits.store(1, Ordering::SeqCst);
                let ready = state.load(Ordering::SeqCst) == words::REQUEST;
                if !ready && !self.stopped() && self.active(slot) != words::RETIRED {
                    // SAFETY: a live event.
                    unsafe { WaitForSingleObject(self.requests[slot], u32::MAX) };
                }
                waits.store(0, Ordering::SeqCst);
            }
        }

        fn request(&self, slot: usize) -> SlotRequest {
            let word = |at: usize| self.read(slot, at);
            let mut request = SlotRequest {
                request: word(24),
                thread: word(32),
                index: word(16) as u32,
                caller: word(40),
                thread_pointer: word(256),
                ..SlotRequest::default()
            };
            for (index, value) in request.integers.iter_mut().enumerate() {
                *value = word(48 + index * 8);
            }
            for (index, value) in request.xmm.iter_mut().enumerate() {
                let (low, high) = (word(96 + index * 16), word(104 + index * 16));
                *value = (u128::from(high) << 64) | u128::from(low);
            }
            for (index, value) in request.stack.iter_mut().enumerate() {
                *value = word(224 + index * 8);
            }
            request
        }

        /// Answers slot `slot`'s request, and wakes its thread if it sleeps.
        pub fn answer(&self, slot: usize, kind: u32, value: u64) {
            self.write(slot, 264, value);
            self.slot_word(slot, 20).store(kind as i32, Ordering::Relaxed);
            self.slot_word(slot, 0).store(words::ANSWER, Ordering::SeqCst);
            if self.slot_word(slot, 8).load(Ordering::SeqCst) != 0 {
                // SAFETY: a live event.
                unsafe { SetEvent(self.answers[slot]) };
            }
        }
    }

    impl Drop for Slots {
        fn drop(&mut self) {
            // SAFETY: each handle and the view were made in `create` and are released once.
            unsafe {
                for event in self.requests.iter().chain(&self.answers).chain([&self.door]) {
                    if !event.is_null() {
                        CloseHandle(*event);
                    }
                }
                if !self.view.is_null() {
                    UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.view.cast() });
                }
                CloseHandle(self.mapping);
            }
        }
    }
}

#[cfg(windows)]
pub use windows::{SlotRequest, Slots};
