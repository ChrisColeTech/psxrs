//! The host's side of the import slots (`constants::slots`): a named block of shared memory and
//! two auto-reset events per slot, made before the image starts. The image opens them by name.
//! Each side spins for a bounded time on the other before it sleeps on an event, and announces
//! its sleep first (`host_waits`, `guest_waits`). To avoid lost wakes, each side stores its
//! own word then reads the other's, both sequentially consistent.

#[cfg(windows)]
mod mapping;
#[cfg(windows)]
pub use mapping::Slots;

#[cfg(windows)]
mod windows {
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::System::Threading::{SetEvent, WaitForSingleObject};

    use super::Slots;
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

    impl Slots {
        fn word(&self, at: usize) -> &AtomicI32 {
            // SAFETY: `at` is inside the block and 4-aligned (the layout's offsets); the view
            // lives as long as `self`.
            unsafe { &*self.view.add(at).cast::<AtomicI32>() }
        }

        fn slot_word(&self, slot: usize, at: usize) -> &AtomicI32 {
            assert!(slot < words::SLOTS);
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

        /// Only after registry stop. Keep the door and workers alive until DONE.
        pub fn cancel_main(&self) {
            self.word(words::CANCEL_MAIN).store(1, Ordering::Release);
        }

        /// A host hook can be waiting for a label the closed queue will never write.
        pub fn hooks_stopped(&self) -> bool {
            self.word(words::CANCEL_MAIN).load(Ordering::Acquire) != 0 || self.stopped()
        }

        /// Ends every wait: the run is over.
        pub fn stop(&self) {
            self.word(8).store(1, Ordering::SeqCst);
            for event in self
                .requests
                .iter()
                .chain(&self.answers)
                .chain([&self.door])
            {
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
                match state.load(Ordering::Acquire) {
                    words::REQUEST => return Some(self.request(slot)),
                    words::IDLE | words::ANSWER => {}
                    _ => {
                        self.stop();
                        return None;
                    }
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
            assert!(slot < words::SLOTS);
            self.write(slot, 264, value);
            self.slot_word(slot, 20)
                .store(kind as i32, Ordering::Relaxed);
            self.slot_word(slot, 0)
                .store(words::ANSWER, Ordering::SeqCst);
            if self.slot_word(slot, 8).load(Ordering::SeqCst) != 0 {
                // SAFETY: a live event.
                unsafe { SetEvent(self.answers[slot]) };
            }
        }

        /// Answers slot `slot`'s hook (`words::HOOK`): its registers, then `INTEGER` `answer`.
        pub fn answer_hook(&self, slot: usize, registers: &[u64; 16], answer: u64) {
            assert!(slot < words::SLOTS);
            for (index, register) in registers.iter().enumerate() {
                self.write(slot, words::VECTORS + index * 8, *register);
            }
            self.answer(slot, words::INTEGER, answer);
        }

        /// Asks slot `slot`'s waiting thread to call `entry` with `arguments`, on itself
        /// (`words::CALL`); it posts the result as a `words::RESULT` request.
        pub fn call(&self, slot: usize, entry: u64, arguments: [u64; 4]) {
            assert!(slot < words::SLOTS);
            for (index, argument) in arguments.into_iter().enumerate() {
                self.write(slot, 48 + index * 8, argument);
            }
            self.answer(slot, words::CALL, entry);
        }
    }

    #[cfg(test)]
    mod tests {
        include!("tests/slots.rs");
    }

    #[cfg(test)]
    pub mod guest {
        include!("slots/guest.rs");
    }
}

#[cfg(windows)]
pub use windows::SlotRequest;
#[cfg(all(windows, test))]
pub use windows::guest::Answer as GuestAnswer;
