use super::Host;
use std::sync::atomic::Ordering;

impl Host {
    pub fn set_host_fps_limit(&self, fps: u32) {
        self.pacing.set(fps);
    }

    pub fn cancel_host_wait(&self) {
        self.pacing.cancel();
    }

    /// Lock-free cumulative counters; does not drain profiling windows or touch the device.
    pub fn diagnostic_counts(&self) -> (u64, u64, u64) {
        (
            self.flips.load(Ordering::Acquire),
            self.submits.load(Ordering::Acquire),
            self.frames_shown(),
        )
    }
}
