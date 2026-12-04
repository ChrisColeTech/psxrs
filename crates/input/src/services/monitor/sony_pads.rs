//! DualSense and DualShock 4 pads over HID: found by a scan every two seconds, read for
//! buttons, sticks and triggers, and driven with the motors and the light bar.

use std::time::{Duration, Instant};

use super::{Held, Link, PadSource};
use crate::constants::{FIRMWARE_REPORT, FIRMWARE_REPORT_MOST, FIRMWARE_VERSION_AT};
use crate::formats::{sony, sony_output};
use crate::model::Output;
use crate::services::platform::{hid_device, hid_discovery};

const SCAN_EVERY: Duration = Duration::from_secs(2);

struct Pad {
    device: hid_device::Device,
    name: String,
    model: u8,
    transport: u8,
    held: Held,
    /// A DualSense whose firmware takes "compatible vibration 2" (`sony::vibration_v2`).
    v2: bool,
    /// What this pad was last given; None before its first report went out.
    sent: Option<Output>,
    sequence: u8,
}

#[derive(Default)]
pub(crate) struct SonyPads {
    pads: Vec<Pad>,
    next_scan: Option<Instant>,
}

impl PadSource for SonyPads {
    fn poll(&mut self, link: &Link, wanted: &Output) {
        // Every two seconds, or at once when a device arrived or left.
        let asked = link.take_rescan();
        if asked || self.next_scan.is_none_or(|due| Instant::now() >= due) {
            self.scan(link);
            self.next_scan = Some(Instant::now() + SCAN_EVERY);
        }
        let mut index = 0;
        while index < self.pads.len() {
            let pad = &mut self.pads[index];
            match pad.device.read() {
                hid_device::Read::Report(report) => {
                    let kind = (pad.model, pad.transport);
                    link.sony_report(&pad.name, kind, &report, &mut pad.held);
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

    fn deliver(&mut self, output: &Output) {
        for pad in &mut self.pads {
            if pad.sent.is_some_and(|sent| sent != *output) {
                pad.send(output);
            }
        }
    }
}

impl SonyPads {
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
                let v2 = model == sony::DS5 && {
                    let shortest = FIRMWARE_VERSION_AT + 2;
                    let length = usize::from(device.info.feature_len);
                    let length = length.clamp(shortest, FIRMWARE_REPORT_MOST);
                    let firmware = device.feature(FIRMWARE_REPORT, length);
                    sony::vibration_v2(device.info.product_id, firmware.as_deref())
                };
                self.pads.push(Pad {
                    device,
                    name,
                    model,
                    transport,
                    held: Held::default(),
                    v2,
                    sent: None,
                    sequence: 0,
                });
            }
        }
    }
}

impl Pad {
    fn send(&mut self, output: &Output) {
        let (model, transport) = (self.model, self.transport);
        let Some(report) = sony_output::report(model, transport, self.sequence, output, self.v2)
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
