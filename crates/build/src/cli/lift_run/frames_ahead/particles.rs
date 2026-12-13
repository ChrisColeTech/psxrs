//! The particle waits ([hooks.c] `hook_frames_particles`, `hook_particle_join`). With two frames
//! in flight, frame N's late particle read and the particle manager's join could see frame N-1's
//! particle chain unfinished (fire and smoke vanished for a frame in the reference).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::{Frames, RBX};

/// How long a wait for a label sleeps between looks.
const LOOK: Duration = Duration::from_micros(20);
/// Calls between the particle wait's lines.
const EVERY: u64 = 1200;

pub(super) struct Particles {
    /// `PSXRS_FRAMES_PARTICLE_WAIT`: 0 none; 1 frame N-1's label; 2 (default) the GPU work
    /// queued so far. The reference's modes 3 to 6 are for its separate compute queue, which
    /// psxrs does not have: its compute rings run in the one command order with the draws.
    wait: u32,
    /// `PSXRS_PARTICLE_JOIN`: 0 as the game; 1 (default, the reference's run setting) the
    /// previous frame's target; 2 no wait.
    join: u32,
    /// The previous join's target: the next one waits for it.
    previous: AtomicU32,
    calls: AtomicU64,
    nanos: AtomicU64,
}

fn mode(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

impl Particles {
    pub(super) fn from_env() -> Self {
        Self {
            wait: mode("PSXRS_FRAMES_PARTICLE_WAIT", 2),
            join: mode("PSXRS_PARTICLE_JOIN", 1),
            previous: AtomicU32::new(0),
            calls: AtomicU64::new(0),
            nanos: AtomicU64::new(0),
        }
    }
}

impl Frames {
    /// [hooks.c] `hook_frames_particles`, modes 2 and 1.
    pub(super) fn particles(&self) {
        let (context, labels) = {
            let state = self.state();
            (state.context, state.labels)
        };
        let particles = &self.particles;
        if particles.wait == 0 || context == 0 || labels == 0 {
            return;
        }
        let start = Instant::now();
        if particles.wait == 2 {
            let _ = (self.guest.settle)();
        } else {
            // Mode 1: frame N-1's label ([ctx+0x130], the last submitted) at [ctx+0x124]'s slot.
            let target = self.u64(context + 0x130).unwrap_or(0) as i64;
            let index = self.u32(context + 0x124).map_or(0, |index| index as i32);
            let holder = self.u64(labels).unwrap_or(0);
            let label = holder.wrapping_add_signed(i64::from(index) * 8);
            while self.u64(label).is_some_and(|value| (value as i64) < target) {
                if (self.guest.stopped)() {
                    return;
                }
                std::thread::sleep(LOOK);
            }
        }
        let spent = start.elapsed().as_nanos() as u64;
        let nanos = particles.nanos.fetch_add(spent, Ordering::Relaxed) + spent;
        let calls = particles.calls.fetch_add(1, Ordering::Relaxed) + 1;
        if calls.is_multiple_of(EVERY) {
            particles.nanos.store(0, Ordering::Relaxed);
            let average = nanos as f64 / 1e6 / EVERY as f64;
            println!("frames ahead: particle wait {average:.2} ms a frame");
        }
    }

    /// [hooks.c] `hook_particle_join` (at the object's label wait): the particle manager waits
    /// for the previous frame's target instead of this frame's; other objects as the game.
    pub(super) fn join(&self, gpr: &[u64; 16]) -> bool {
        let object = gpr[RBX];
        if object != self.base + self.at.particle_manager || self.particles.join == 0 {
            return false;
        }
        if self.particles.join == 2 {
            return true;
        }
        let holder = self.u64(self.base + self.at.labels).unwrap_or(0);
        let index = self.u32(object + 0x1b8c).map_or(0, |index| index as i32);
        let target = self.u32(object + 0x1b88).unwrap_or(0);
        let label = holder.wrapping_add_signed(i64::from(index) * 8);
        let wait_for = self.particles.previous.swap(target, Ordering::Relaxed);
        while self.u32(label).is_some_and(|value| value < wait_for) {
            if (self.guest.stopped)() {
                return false;
            }
            std::thread::sleep(LOOK);
        }
        true
    }
}
