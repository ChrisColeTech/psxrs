//! The polling thread: every pad's buttons, sticks and triggers as events, and the motors and
//! light bar a title asks for delivered to every pad that has them.

#[cfg(windows)]
mod sony_pads;
#[cfg(windows)]
mod xinput_pads;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc::Sender};
use std::thread::JoinHandle;

use crate::model::{Axes, Event, Output};

pub struct Monitor {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    devices: Arc<Mutex<Vec<String>>>,
    output: Arc<Mutex<Output>>,
}

impl Monitor {
    pub fn start(sender: Sender<Event>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let devices = Arc::new(Mutex::new(Vec::new()));
        let output = Arc::new(Mutex::new(Output::default()));
        let link = Link {
            sender,
            devices: devices.clone(),
        };
        let (thread_stop, thread_output) = (stop.clone(), output.clone());
        let thread = std::thread::Builder::new()
            .name("input monitor".to_string())
            .spawn(move || run(&link, &thread_stop, &thread_output))
            .ok();
        Self {
            stop,
            thread,
            devices,
            output,
        }
    }

    pub fn devices(&self) -> Vec<String> {
        match self.devices.lock() {
            Ok(devices) => devices.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// The motors and light bar every pad should now have; delivered by the polling thread.
    pub fn set_output(&self, output: Output) {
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

/// Where the polling thread reports: the event channel and the list of present devices.
pub(crate) struct Link {
    sender: Sender<Event>,
    devices: Arc<Mutex<Vec<String>>>,
}

impl Link {
    pub fn connected(&self, name: &str) {
        self.update(|list| list.push(name.to_string()));
        let _ = self.sender.send(Event::Connected {
            device: name.to_string(),
        });
    }

    pub fn disconnected(&self, name: &str) {
        self.update(|list| list.retain(|device| device != name));
        let _ = self.sender.send(Event::Disconnected {
            device: name.to_string(),
        });
    }

    pub fn buttons(&self, device: &str, before: u32, after: u32) {
        for (button, pressed) in crate::formats::xinput::changes(before, after) {
            let _ = self.sender.send(Event::Button {
                device: device.to_string(),
                button,
                pressed,
            });
        }
    }

    pub fn axes(&self, device: &str, before: Axes, after: Axes) {
        if before != after {
            let _ = self.sender.send(Event::Axes {
                device: device.to_string(),
                axes: after,
            });
        }
    }

    fn update(&self, update: impl FnOnce(&mut Vec<String>)) {
        match self.devices.lock() {
            Ok(mut list) => update(&mut list),
            Err(poisoned) => update(&mut poisoned.into_inner()),
        }
    }
}

#[cfg(windows)]
fn run(link: &Link, stop: &AtomicBool, output: &Mutex<Output>) {
    let mut xinput = xinput_pads::XinputPads::default();
    let mut sony = sony_pads::SonyPads::default();
    while !stop.load(Ordering::Acquire) {
        let wanted = output
            .lock()
            .map_or_else(|poisoned| *poisoned.into_inner(), |slot| *slot);
        xinput.poll(link, &wanted);
        sony.poll(link, &wanted);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    // The monitor ends: no pad is left running its motors.
    let quiet = Output::default();
    xinput.deliver(&quiet);
    sony.deliver(&quiet);
}

#[cfg(not(windows))]
fn run(_link: &Link, stop: &AtomicBool, _output: &Mutex<Output>) {
    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
