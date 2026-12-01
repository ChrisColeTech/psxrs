//! DualSense and DualShock 4 pads over HID: found by a scan every two seconds, read for
//! buttons, sticks and triggers, and driven with the motors and the light bar.

use std::time::{Duration, Instant};

use super::Link;
use crate::formats::{sony, sony_output};
use crate::model::{Axes, Output};
use crate::services::platform::{hid_device, hid_discovery};

const SCAN_EVERY: Duration = Duration::from_secs(2);

struct Pad {
    device: hid_device::Device,
    name: String,
    model: u8,
    transport: u8,
    buttons: u32,
    axes: Axes,
    /// What this pad was last given; None before its first report went out.
    sent: Option<Output>,
    sequence: u8,
}

#[derive(Default)]
pub(crate) struct SonyPads {
    pads: Vec<Pad>,
    next_scan: Option<Instant>,
}

impl SonyPads {
    pub fn poll(&mut self, link: &Link, wanted: &Output) {
        if self.next_scan.is_none_or(|due| Instant::now() >= due) {
            self.scan(link);
            self.next_scan = Some(Instant::now() + SCAN_EVERY);
        }
        let mut index = 0;
        while index < self.pads.len() {
            let pad = &mut self.pads[index];
            match pad.device.read() {
                hid_device::Read::Report(report) => {
                    if let Some(state) = sony::decode(pad.model, pad.transport, &report) {
                        link.buttons(&pad.name, pad.buttons, state.buttons);
                        link.axes(&pad.name, pad.axes, state.axes);
                        (pad.buttons, pad.axes) = (state.buttons, state.axes);
                    }
                }
                hid_device::Read::Empty => {}
                hid_device::Read::Gone(_) => {
                    let gone = self.pads.remove(index);
                    link.disconnected(&gone.name);
                    continue;
                }
            }
            // A pad that was never told anything keeps its own light: nothing is sent until
            // a title asks for something.
            let asked = pad.sent.unwrap_or_default() != *wanted;
            if asked {
                pad.send(wanted);
            }
            index += 1;
        }
    }

    /// Gives every pad that was driven `output` now.
    pub fn deliver(&mut self, output: &Output) {
        for pad in &mut self.pads {
            if pad.sent.is_some_and(|sent| sent != *output) {
                pad.send(output);
            }
        }
    }

    fn scan(&mut self, link: &Link) {
        for info in hid_discovery::enumerate() {
            if self
                .pads
                .iter()
                .any(|pad| pad.device.info.path == info.path)
            {
                continue;
            }
            let model = sony::model(info.vendor, info.product_id);
            let transport = sony::transport(model, info.input_len, info.output_len);
            if transport == 0 {
                continue;
            }
            let name = match (info.product.is_empty(), model) {
                (false, _) => info.product.clone(),
                (true, sony::DS5) => "DualSense".to_string(),
                (true, _) => "DualShock 4".to_string(),
            };
            if let Some(device) = hid_device::Device::open(info) {
                link.connected(&name);
                self.pads.push(Pad {
                    device,
                    name,
                    model,
                    transport,
                    buttons: 0,
                    axes: Axes::default(),
                    sent: None,
                    sequence: 0,
                });
            }
        }
    }
}

impl Pad {
    fn send(&mut self, output: &Output) {
        let Some(report) = sony_output::report(self.model, self.transport, self.sequence, output)
        else {
            return;
        };
        self.sequence = self.sequence.wrapping_add(1);
        // One attempt per change: a pad that cannot be written (opened read-only, or busy
        // for longer than the write's wait) is not retried every poll.
        let _ = self.device.write(&report);
        self.sent = Some(*output);
    }
}
