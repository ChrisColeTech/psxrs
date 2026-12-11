//! The polling thread: every pad's buttons, sticks and triggers as events, and the motors and
//! light bar a title asks for delivered to every pad that has them.

#[cfg(target_os = "macos")]
mod gamecontroller_pads;
#[cfg(target_os = "macos")]
mod iohid_pads;
mod link;
pub mod recorded;
#[cfg(windows)]
mod sony_pads;
#[cfg(windows)]
mod xinput_pads;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc::Sender};
use std::thread::JoinHandle;

pub use link::{Held, Link};

use crate::formats::layout::PadMap;
use crate::formats::rumble::Rumble;
use crate::model::{Event, Output};

pub struct Monitor {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    devices: Arc<Mutex<Vec<String>>>,
    output: Arc<Mutex<Output>>,
    map: Arc<Mutex<PadMap>>,
    rumble: Mutex<Rumble>,
    rescan: Arc<AtomicBool>,
}

/// Pads the polling thread reads and drives. A source opens nothing before its first `poll`.
pub trait PadSource {
    /// Reports what changed, and gives the pads `wanted` when they have something else.
    fn poll(&mut self, link: &Link, wanted: &Output);

    /// Gives every pad that was driven `output` now.
    fn deliver(&mut self, output: &Output);
}

pub type PadSources = Vec<Box<dyn PadSource>>;

impl Monitor {
    /// Reads and drives this machine's pads.
    pub fn start(sender: Sender<Event>) -> Self {
        Self::start_with(sender, true, pads)
    }

    /// With `read`, polls what `open` makes, on the polling thread. Without it, `open` is never
    /// called and there is no thread: no pad is opened, read or driven.
    pub fn start_with(
        sender: Sender<Event>,
        read: bool,
        open: impl FnOnce() -> PadSources + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let devices = Arc::new(Mutex::new(Vec::new()));
        let output = Arc::new(Mutex::new(Output::default()));
        let map = Arc::new(Mutex::new(PadMap::default()));
        let link = Link::with_shared(sender, devices.clone(), map.clone());
        let rescan = link.rescan_flag();
        let (thread_stop, thread_output) = (stop.clone(), output.clone());
        let start = move || {
            std::thread::Builder::new()
                .name("input monitor".to_string())
                .spawn(move || run(open(), &link, &thread_stop, &thread_output))
                .ok()
        };
        let thread = if read { start() } else { None };
        Self {
            stop,
            thread,
            devices,
            output,
            map,
            rumble: Mutex::new(Rumble::default()),
            rescan,
        }
    }

    /// A device arrived or left (the window's `WM_DEVICECHANGE`, as nxrs's `device_changed`):
    /// the HID pads are scanned at the next poll instead of within two seconds. XInput's four
    /// slots are read at every poll anyway.
    pub fn rescan(&self) {
        self.rescan.store(true, Ordering::Release);
    }

    /// The player's `button_layout` / `button_map` table and rumble settings, from now on.
    pub fn configure(&self, map: PadMap, rumble: Rumble) {
        *self.map.lock().unwrap_or_else(PoisonError::into_inner) = map;
        *self.rumble.lock().unwrap_or_else(PoisonError::into_inner) = rumble;
    }

    pub fn devices(&self) -> Vec<String> {
        match self.devices.lock() {
            Ok(devices) => devices.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// The motors and light bar every pad should now have, the motors through the rumble
    /// settings; delivered by the polling thread.
    pub fn set_output(&self, output: Output) {
        let output = self
            .rumble
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .apply(output);
        match self.output.lock() {
            Ok(mut slot) => *slot = output,
            Err(poisoned) => *poisoned.into_inner() = output,
        }
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// This machine's pads.
#[cfg(windows)]
pub fn pads() -> PadSources {
    vec![
        Box::new(xinput_pads::XinputPads::default()),
        Box::new(sony_pads::SonyPads::default()),
    ]
}

/// This macOS machine's pads: GameController for non-Sony pads, and IOHID raw reports for the
/// DualSense and DualShock 4 (the M4 "which source wins" rule: IOHID wins for Sony).
#[cfg(target_os = "macos")]
pub fn pads() -> PadSources {
    vec![
        Box::new(gamecontroller_pads::GamecontrollerPads::default()),
        Box::new(iohid_pads::IohidPads::default()),
    ]
}

/// No pad reader exists for this host yet.
#[cfg(not(any(windows, target_os = "macos")))]
pub fn pads() -> PadSources {
    Vec::new()
}

fn run(mut pads: PadSources, link: &Link, stop: &AtomicBool, output: &Mutex<Output>) {
    while !stop.load(Ordering::Acquire) {
        let wanted = output
            .lock()
            .map_or_else(|poisoned| *poisoned.into_inner(), |slot| *slot);
        for source in &mut pads {
            source.poll(link, &wanted);
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    // The monitor ends: no pad is left running its motors.
    for source in &mut pads {
        source.deliver(&Output::default());
    }
}
