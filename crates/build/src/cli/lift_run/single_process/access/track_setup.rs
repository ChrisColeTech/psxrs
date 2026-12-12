//! The write watch's set-up for a run (`track.rs`): the page guard over the image's window, the
//! tracker on it, the device's side (`os::watch::DeviceMemory`: what it wrote, what it will
//! import), and the tracker's progress line. `PSXRS_LIFT_TRACK=off` runs without it.

use std::sync::{Arc, OnceLock};

use super::track::{Protection, Tracker};
use crate::constants::track::{SWITCH_ENV, SWITCH_OFF};
use crate::services::platform::{LiftImage, PageGuard};

impl Protection for &'static PageGuard {
    fn pages(&self) -> u64 {
        PageGuard::pages(self)
    }
    fn armed(&self, page: u64) -> bool {
        PageGuard::armed(self, page)
    }
    fn arm(&self, first: u64, count: u64) -> u64 {
        PageGuard::arm(self, first, count)
    }
    fn disarm(&self, first: u64, count: u64) {
        PageGuard::disarm(self, first, count)
    }
    fn set_plain(&self, first: u64, count: u64, plain: bool) {
        PageGuard::set_plain(self, first, count, plain)
    }
    fn writes(&self) -> u64 {
        PageGuard::faults(self)
    }
    fn wrote(&self, first: u64, count: u64) {
        PageGuard::wrote(self, first, count)
    }
    fn armed_writes(&self, first: u64, count: u64) -> Option<u64> {
        PageGuard::armed_writes(self, first, count)
    }
}

/// The device's writes and imports, told to the tracker by guest address.
struct Device {
    tracker: Arc<Tracker>,
    base: u64,
}

impl os::watch::DeviceMemory for Device {
    fn wrote(&self, ranges: &[(u64, u64)]) {
        self.tracker.device_wrote(ranges);
    }

    fn importing(&self, pointer: usize, bytes: u64, import: &mut dyn FnMut()) {
        match (pointer as u64).checked_sub(self.base) {
            Some(address) => self.tracker.importing(address, bytes, import),
            None => import(),
        }
    }
}

/// The run's tracker and guard, for the progress line.
static RUN: OnceLock<(Arc<Tracker>, &'static PageGuard)> = OnceLock::new();

/// The run's write watch over the prepared `image`, or none when the switch is off.
pub(in super::super) fn tracker(image: &LiftImage) -> Result<Option<Arc<Tracker>>, String> {
    if std::env::var(SWITCH_ENV).is_ok_and(|switch| switch == SWITCH_OFF) {
        eprintln!("lift track: {SWITCH_ENV}={SWITCH_OFF}: no write watch, every look reads");
        return Ok(None);
    }
    let guard = PageGuard::install(image.base, image.bound)?;
    let tracker = Arc::new(Tracker::new(Box::new(guard)));
    let device = Device {
        tracker: Arc::clone(&tracker),
        base: image.base as u64,
    };
    if !os::watch::register_device_memory(Box::new(device)) {
        return Err("the write tracker's device side was registered twice".into());
    }
    let _ = RUN.set((Arc::clone(&tracker), guard));
    Ok(Some(tracker))
}

/// `lift progress track: ...`, since the run started; nothing without a tracker.
pub(in super::super::super) fn progress_line() -> String {
    let Some((tracker, guard)) = RUN.get() else {
        return String::new();
    };
    let [looks, written, armed, device] = tracker.counts();
    format!(
        "lift progress track: {looks} looks, {written} pages found written, {armed} armed, \
         {} write faults, {device} device-written ranges, {} layout changes\n",
        guard.faults(),
        tracker.layout_changes(),
    )
}
