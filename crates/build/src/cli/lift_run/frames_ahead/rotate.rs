//! The ring allocators' third slots and the frees held a frame ([hooks.c] `hook_frames_rotate`,
//! `frames_free_held`, `hook_frames_free`).

use super::{Frames, R12, R13, State};

/// The five per-frame ring allocators in the graphics context: base[2], cur, end, size, idx.
const RINGS: [u64; 5] = [0x28, 0x58, 0x88, 0xb8, 0xe8];
const RAX: usize = 0;
const RCX: usize = 1;

fn set(name: &str) -> bool {
    std::env::var(name).is_ok_and(|value| value == "1")
}

impl Frames {
    /// [hooks.c] `hook_frames_rotate`: the allocator slot switch over three physical buffers
    /// (the third allocated from the game's own pools at the first switch).
    pub(super) fn rotate(&self, gpr: &mut [u64; 16]) -> bool {
        let context = gpr[R12];
        let mut state = self.state();
        if state.ready < 0 {
            self.third_slots(&mut state, context);
        }
        for (ring, offset) in RINGS.iter().enumerate() {
            let a = context + offset;
            let (Some(index), Some(size)) = (self.u32(a + 0x28), self.u32(a + 0x20)) else {
                return false;
            };
            let (Some(first), Some(second)) = (self.u64(a), self.u64(a + 8)) else {
                return false;
            };
            let mut base = [first, second];
            let next = (index ^ 1) as usize;
            if state.ready > 0 && state.active[ring] < 0 {
                state.phys[ring] = [first, second, state.third[ring]];
                state.active[ring] = (index & 1) as i32;
            }
            if state.ready > 0 {
                state.active[ring] = (state.active[ring] + 1) % 3;
                base[next] = state.phys[ring][state.active[ring] as usize];
                self.put(a + next as u64 * 8, &base[next].to_le_bytes());
            }
            self.put(a + 0x28, &(next as u32).to_le_bytes());
            self.put(a + 0x10, &base[next].to_le_bytes());
            let end = base[next] + u64::from(size);
            self.put(a + 0x18, &end.to_le_bytes());
        }
        let (Some(rcx), Some(rax)) = (
            self.u64(context + 0xe8 + 0x18),
            self.u64(self.base + self.at.rotate_rax),
        ) else {
            return false;
        };
        gpr[RCX] = rcx;
        gpr[RAX] = rax;
        true
    }

    /// The first switch: a third slot per ring from its pool, the copy mode
    /// (`PSXRS_FRAMES_COPY=1`; the reference's final setting leaves it off) and the pool's frees
    /// one frame later (`PSXRS_FRAMES_FREE_RING=1`; off, as the reference's default).
    fn third_slots(&self, state: &mut State, context: u64) {
        state.ready = 1;
        let mut sum = 0u64;
        for (ring, offset) in RINGS.iter().enumerate() {
            let size = u64::from(self.u32(context + offset + 0x20).unwrap_or(0));
            let pool = self.base + self.at.pools[ring];
            let entry = self.base + self.at.allocate;
            let address = (self.guest.call)(entry, [pool, size, 0x400, 0x2e]).unwrap_or(0);
            if address == 0 {
                println!("frames ahead: slot {ring} ({size} bytes) not allocated");
                state.ready = 0;
                break;
            }
            state.third[ring] = address;
            sum += size;
        }
        let copy = self.base + self.at.copy_mode;
        let mut before = [0];
        let _ = self.guest.memory.read(copy, &mut before);
        if state.ready > 0 && set("PSXRS_FRAMES_COPY") {
            self.put(copy, &[1]);
        }
        let mut after = [0];
        let _ = self.guest.memory.read(copy, &mut after);
        let ready = if state.ready > 0 { "ready" } else { "FAILED" };
        let megabytes = sum as f64 / 1_048_576.0;
        println!(
            "frames ahead: third slots {ready} ({megabytes:.1} MB), copy mode {} -> {}",
            before[0], after[0]
        );
        if state.ready > 0 && set("PSXRS_FRAMES_FREE_RING") {
            let pool = self.base + self.at.pools[0];
            let _ = (self.guest.call)(self.base + self.at.free_mark, [pool, 0, 0, 0]);
            println!("frames ahead: pool free ring one frame later");
        }
    }

    /// [hooks.c] `frames_free_held`: the held record's items back to their pools, then its array.
    fn free_held(&self, state: &mut State) {
        let array = u64::from_le_bytes(state.held[..8].try_into().unwrap_or([0; 8]));
        let count = i32::from_le_bytes(state.held[8..12].try_into().unwrap_or([0; 4]));
        for item in 0..count.max(0) as u64 {
            let at = array + item * 16;
            let index = self.u32(at).map_or(0, |index| i64::from(index as i32));
            let pool = (self.base + self.at.pools[0]).wrapping_add_signed(index * 0xc0);
            let address = self.u64(at + 8).unwrap_or(0);
            let _ = (self.guest.call)(self.base + self.at.free, [pool, address, 0, 0]);
        }
        if array != 0 {
            let _ = (self.guest.call)(self.base + self.at.free_array, [array, 0, 0, 0]);
        }
        state.held = [0; 24];
    }

    /// [hooks.c] `hook_frames_free`: before the game frees the new slot's items, that record is
    /// swapped with the one held back a frame; a list being torn down (0x10) frees the held one.
    pub(super) fn free(&self, gpr: &[u64; 16]) {
        let mut state = self.state();
        if state.ready <= 0 {
            return;
        }
        let list = gpr[R13];
        if self.u32(list + 4) == Some(0x10) {
            self.free_held(&mut state);
            return;
        }
        let Some(slot) = self.u32(list + 8) else {
            return;
        };
        let record = list + 0x10 + (1 - i64::from(slot as i32)) as u64 * 24;
        let mut swapped = [0; 24];
        if self.guest.memory.read(record, &mut swapped).is_err() {
            return;
        }
        self.put(record, &state.held);
        state.held = swapped;
    }
}
