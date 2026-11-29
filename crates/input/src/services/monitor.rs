use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc::Sender};
use std::thread::JoinHandle;

use crate::model::Event;

pub struct Monitor {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    devices: Arc<Mutex<Vec<String>>>,
}

impl Monitor {
    pub fn start(sender: Sender<Event>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let devices = Arc::new(Mutex::new(Vec::new()));
        let thread_stop = stop.clone();
        let thread_devices = devices.clone();
        let thread = std::thread::Builder::new()
            .name("input monitor".to_string())
            .spawn(move || run(sender, thread_stop, thread_devices))
            .ok();
        Self {
            stop,
            thread,
            devices,
        }
    }

    pub fn devices(&self) -> Vec<String> {
        match self.devices.lock() {
            Ok(devices) => devices.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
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

#[cfg(windows)]
fn run(sender: Sender<Event>, stop: Arc<AtomicBool>, devices: Arc<Mutex<Vec<String>>>) {
    use crate::formats::{sony, xinput};
    use crate::services::platform::{hid_device, hid_discovery, xinput as xinput_platform};

    struct Sony {
        device: hid_device::Device,
        name: String,
        model: u8,
        transport: u8,
        buttons: u32,
    }

    let mut xinput_buttons = [None; 4];
    let mut sony_devices: Vec<Sony> = Vec::new();
    let mut next_scan = std::time::Instant::now();
    while !stop.load(Ordering::Acquire) {
        for user in 0..4u32 {
            let now = xinput_platform::state(user).map(|pad| xinput::buttons(&pad));
            let previous = xinput_buttons[user as usize];
            let name = format!("XInput pad {}", user + 1);
            match (previous, now) {
                (None, Some(buttons)) => {
                    connected(&sender, &devices, &name);
                    emit_changes(&sender, &name, 0, buttons);
                }
                (Some(before), Some(after)) => emit_changes(&sender, &name, before, after),
                (Some(_), None) => disconnected(&sender, &devices, &name),
                (None, None) => {}
            }
            xinput_buttons[user as usize] = now;
        }
        if std::time::Instant::now() >= next_scan {
            for info in hid_discovery::enumerate() {
                let key = String::from_utf16_lossy(&info.path);
                if sony_devices
                    .iter()
                    .any(|open| String::from_utf16_lossy(&open.device.info.path) == key)
                {
                    continue;
                }
                let model = sony::model(info.vendor, info.product_id);
                let transport = sony::transport(model, info.input_len, info.output_len);
                if transport == 0 {
                    continue;
                }
                let name = if info.product.is_empty() {
                    if model == sony::DS5 {
                        "DualSense".to_string()
                    } else {
                        "DualShock 4".to_string()
                    }
                } else {
                    info.product.clone()
                };
                if let Some(device) = hid_device::Device::open(info) {
                    connected(&sender, &devices, &name);
                    sony_devices.push(Sony {
                        device,
                        name,
                        model,
                        transport,
                        buttons: 0,
                    });
                }
            }
            next_scan = std::time::Instant::now() + std::time::Duration::from_secs(2);
        }
        let mut index = 0;
        while index < sony_devices.len() {
            let open = &mut sony_devices[index];
            match open.device.read() {
                hid_device::Read::Report(report) => {
                    if let Some(state) = sony::decode(open.model, open.transport, &report) {
                        emit_changes(&sender, &open.name, open.buttons, state.buttons);
                        open.buttons = state.buttons;
                    }
                    index += 1;
                }
                hid_device::Read::Empty => index += 1,
                hid_device::Read::Gone(_) => {
                    let gone = sony_devices.remove(index);
                    disconnected(&sender, &devices, &gone.name);
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
}

#[cfg(not(windows))]
fn run(_sender: Sender<Event>, stop: Arc<AtomicBool>, _devices: Arc<Mutex<Vec<String>>>) {
    while !stop.load(Ordering::Acquire) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

fn emit_changes(sender: &Sender<Event>, device: &str, before: u32, after: u32) {
    for (button, pressed) in crate::formats::xinput::changes(before, after) {
        let _ = sender.send(Event::Button {
            device: device.to_string(),
            button,
            pressed,
        });
    }
}

fn connected(sender: &Sender<Event>, devices: &Mutex<Vec<String>>, name: &str) {
    mutate_devices(devices, |list| list.push(name.to_string()));
    let _ = sender.send(Event::Connected {
        device: name.to_string(),
    });
}

fn disconnected(sender: &Sender<Event>, devices: &Mutex<Vec<String>>, name: &str) {
    mutate_devices(devices, |list| list.retain(|device| device != name));
    let _ = sender.send(Event::Disconnected {
        device: name.to_string(),
    });
}

fn mutate_devices(devices: &Mutex<Vec<String>>, update: impl FnOnce(&mut Vec<String>)) {
    match devices.lock() {
        Ok(mut list) => update(&mut list),
        Err(poisoned) => update(&mut poisoned.into_inner()),
    }
}
