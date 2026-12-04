//! What a run's window shows: how many of its frames reached it, and whether the swapchain covers
//! what is painted there. The presenter writes these; whoever holds a copy reads them without the
//! presenter's lock, so reading never waits for a present.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::Host;
use crate::model::Error;

#[derive(Clone, Debug, Default)]
pub(crate) struct Shown {
    frames: Arc<AtomicU64>,
    covers: Arc<AtomicBool>,
}

impl Shown {
    #[cfg(test)]
    pub fn count(&self) -> u64 {
        self.frames.load(Ordering::Acquire)
    }

    pub fn add(&self) {
        self.frames.fetch_add(1, Ordering::Release);
    }

    /// The window has a swapchain, whose pictures cover what is painted on the window.
    pub fn cover(&self) {
        self.covers.store(true, Ordering::Release);
    }
}

impl Host {
    /// The frames shown in the window: not blank flips, refused ones, or ones that found the
    /// window without any area.
    pub fn frames_shown(&self) -> u64 {
        self.shown.frames.load(Ordering::Acquire)
    }

    /// Whether the swapchain covers what is painted on the window (a blank flip covers it too).
    pub fn covers_window(&self) -> bool {
        self.shown.covers.load(Ordering::Acquire)
    }

    /// Shows a painted picture (B, G, R, A bytes) in place of the run's frames, from now on: a
    /// later frame is kept for captures and not shown. False when the window could not show it
    /// yet. It may wait for the device, so it is not for the window's thread.
    pub fn show_panel(&self, width: u32, height: u32, bgra: &[u8]) -> Result<bool, Error> {
        self.lock()?.present_panel(width, height, bgra)
    }
}
