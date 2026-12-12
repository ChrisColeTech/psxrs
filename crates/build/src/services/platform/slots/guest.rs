// The runner's side of a slot, for tests that play the guest thread without a runner: a post as
// `lift/runner_transport_c/slots.rs` writes it, and the wait for the host's answer.
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Threading::SetEvent;

use super::{SlotRequest, Slots, words};

/// What the host answered: its kind and value, the first four integers (a call's arguments)
/// and the vector words (a hook's registers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub kind: u32,
    pub value: u64,
    pub integers: [u64; 4],
    pub vectors: [u64; 16],
}

impl Slots {
    /// Posts `request` in slot `slot` as its thread does, and wakes a sleeping host.
    pub fn post_as_guest(&self, slot: usize, request: &SlotRequest) {
        self.slot_word(slot, 12)
            .store(words::IN_USE, Ordering::SeqCst);
        for (at, value) in [
            (16, u64::from(request.index)),
            (24, request.request),
            (32, request.thread),
            (40, request.caller),
            (256, request.thread_pointer),
        ] {
            self.write(slot, at, value);
        }
        for (index, value) in request.integers.iter().enumerate() {
            self.write(slot, 48 + index * 8, *value);
        }
        for (index, value) in request.xmm.iter().enumerate() {
            self.write(slot, words::VECTORS + index * 16, *value as u64);
            self.write(slot, words::VECTORS + index * 16 + 8, (*value >> 64) as u64);
        }
        for (index, value) in request.stack.iter().enumerate() {
            self.write(slot, 224 + index * 8, *value);
        }
        self.slot_word(slot, 0)
            .store(words::REQUEST, Ordering::SeqCst);
        if self.slot_word(slot, 4).load(Ordering::SeqCst) != 0 {
            // SAFETY: a live event; the host announced its sleep.
            unsafe { SetEvent(self.requests[slot]) };
        }
    }

    /// The host's answer in slot `slot`, taken as its thread takes it; `None` after `limit`.
    pub fn answer_as_guest(&self, slot: usize, limit: Duration) -> Option<Answer> {
        let start = Instant::now();
        while self.slot_word(slot, 0).load(Ordering::Acquire) != words::ANSWER {
            if start.elapsed() > limit {
                return None;
            }
            std::thread::yield_now();
        }
        let answer = Answer {
            kind: self.slot_word(slot, 20).load(Ordering::Relaxed) as u32,
            value: self.read(slot, 264),
            integers: std::array::from_fn(|index| self.read(slot, 48 + index * 8)),
            vectors: std::array::from_fn(|index| self.read(slot, words::VECTORS + index * 8)),
        };
        self.slot_word(slot, 0).store(words::IDLE, Ordering::SeqCst);
        Some(answer)
    }
}
