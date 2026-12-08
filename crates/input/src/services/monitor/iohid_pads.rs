//! DualSense and DualShock 4 pads over IOHID (docs/13 §4.3): the adapter's manager captures the
//! raw reports into a queue and the source drains them straight into the portable `sony` readers,
//! unchanged — so the report handling stays byte-parity with the Windows `sony_pads` path,
//! touchpad and motion included. It also drives the motors and light bar through `sony_output`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::{Held, Link, PadSource};
use crate::formats::{sony, sony_output};
use crate::model::Output;
use crate::services::platform::macos;

const SCAN_EVERY: Duration = Duration::from_secs(2);
/// The longest report a DualSense or DualShock 4 sends (Bluetooth), for the read buffer.
const REPORT_BUFFER: usize = 80;

struct Pad {
    location: u64,
    name: String,
    model: u8,
    transport: u8,
    held: Held,
    /// A DualSense drives "compatible vibration 2"; the IOHID source does not read the firmware
    /// feature report, so it takes the portable parser's missing-report default (`true`).
    v2: bool,
    sent: Option<Output>,
    sequence: u8,
}

#[derive(Default)]
pub struct IohidPads {
    pads: Vec<Pad>,
    next_scan: Option<Instant>,
    started: bool,
}

impl PadSource for IohidPads {
    fn poll(&mut self, link: &Link, wanted: &Output) {
        if !self.started {
            self.started = macos::iohid_start();
        }
        if link.take_rescan() || self.next_scan.is_none_or(|due| Instant::now() >= due) {
            self.scan(link);
            self.next_scan = Some(Instant::now() + SCAN_EVERY);
        }
        let mut buffer = [0u8; REPORT_BUFFER];
        for pad in &mut self.pads {
            while let Some(length) = macos::iohid_read(pad.location, &mut buffer) {
                let report = &buffer[..length];
                let transport = if pad.transport != 0 {
                    pad.transport
                } else {
                    let guessed = report_transport(report);
                    if guessed != 0 {
                        pad.transport = guessed;
                    }
                    guessed
                };
                if transport != 0 {
                    link.sony_report(&pad.name, (pad.model, transport), report, &mut pad.held);
                }
            }
            let asked = pad.sent.unwrap_or_default() != *wanted;
            if asked {
                pad.send(wanted);
            }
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

impl Drop for IohidPads {
    fn drop(&mut self) {
        if self.started {
            macos::iohid_stop();
        }
    }
}

impl IohidPads {
    fn scan(&mut self, link: &Link) {
        let count = macos::iohid_count();
        let mut seen = HashSet::new();
        for index in 0..count {
            let Some(info) = macos::iohid_device(index) else {
                continue;
            };
            let model = sony::model(info.vendor_id, info.product_id);
            if model == 0 {
                continue;
            }
            seen.insert(info.location);
            if self.pads.iter().any(|pad| pad.location == info.location) {
                continue;
            }
            let product = info.name();
            let name = match (product.is_empty(), model) {
                (false, _) => product,
                (true, sony::DS5) => "DualSense".to_string(),
                (true, _) => "DualShock 4".to_string(),
            };
            self.pads.push(Pad {
                location: info.location,
                name: name.clone(),
                model,
                transport: 0,
                held: Held::default(),
                v2: model == sony::DS5,
                sent: None,
                sequence: 0,
            });
            link.connected(&name);
        }
        let mut gone = Vec::new();
        self.pads.retain(|pad| {
            let present = seen.contains(&pad.location);
            if !present {
                gone.push(pad.name.clone());
            }
            present
        });
        for name in gone {
            link.disconnected(&name);
        }
    }
}

/// The transport a report's own bytes imply: a 64-byte report led by the USB id, or the 78-byte
/// Bluetooth report. None: a report form the `sony` readers do not recognize.
fn report_transport(report: &[u8]) -> u8 {
    match report.first() {
        Some(&1) if report.len() == 64 => sony::USB,
        Some(_) if report.len() == 78 => sony::BLUETOOTH,
        _ => 0,
    }
}

impl Pad {
    fn send(&mut self, output: &Output) {
        let (model, transport) = (self.model, self.transport);
        if transport == 0 {
            return;
        }
        let Some(report) = sony_output::report(model, transport, self.sequence, output, self.v2)
        else {
            return;
        };
        self.sequence = self.sequence.wrapping_add(1);
        // One attempt per change, as the Windows path does.
        let _ = macos::iohid_write(self.location, &report);
        self.sent = Some(*output);
    }
}
