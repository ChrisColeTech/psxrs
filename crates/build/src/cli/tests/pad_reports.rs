#![allow(clippy::expect_used, clippy::panic)]

//! G5 by recorded reports (docs/11 §6.2, C5): pad reports, built from SDL's layouts
//! (`pad_report_bytes.rs`), go through the real parsers and change tracking (`input`'s
//! `Recorded` source and `Link`), the front's merge of sources (`input::model::source_state`,
//! the same steps as `front`'s `presses::send_axes`), the window's route to the guest pad
//! (`PadRoute`), and `libScePad`'s `scePadRead` through the registry. Every button and every
//! stick and trigger, on every report form of both Sony pads and on XInput.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use input::model::source_state::{Snapshot, Sources};
use input::services::monitor::recorded::{Recorded, Report};
use input::services::monitor::{Link, PadSource};
use os::{Args, Backend, Call, Registry, RegistryError, Value};

use super::PadRoute;

#[path = "pad_report_bytes.rs"]
pub mod bytes;
#[path = "pad_report_cases.rs"]
mod cases;
#[path = "pad_report_motion.rs"]
mod motion;
#[path = "pad_report_settings.rs"]
mod settings;

const LIBRARY: &str = "libScePad";
const INIT: &str = "hv1luiJrqQM";
const OPEN: &str = "xk0AcarP3V4";
const READ: &str = "q1cHNfGycLI";
const RESET_ORIENTATION: &str = "rIZnR6eSpvk";
const BUFFER: u64 = 0x1_0000;
const DATA: usize = 120;
const SAMPLES: usize = 64;

struct Guest<'a> {
    integers: &'a [u64],
    memory: &'a Mutex<Vec<u8>>,
}

impl Args for Guest<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let start = (address - BUFFER) as usize;
        let mut memory = self.memory.lock().expect("memory");
        memory[start..start + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
}

/// One pad's whole way to the guest.
pub struct Path {
    link: Link,
    events: Receiver<input::Event>,
    sources: Sources,
    sent: Snapshot,
    route: PadRoute,
    registry: Registry,
    memory: Mutex<Vec<u8>>,
    /// Every event the parsers produced, in order.
    pub seen: Vec<input::Event>,
}

impl Path {
    pub fn new() -> Self {
        let (sender, events) = channel();
        let route = PadRoute::default();
        let mut registry = Registry::default();
        os::register_pad(&mut registry, route.pad()).expect("libScePad");
        let path = Self {
            link: Link::new(sender),
            events,
            sources: Sources::new(true),
            sent: Snapshot::default(),
            route,
            registry,
            memory: Mutex::new(vec![0; DATA * SAMPLES]),
            seen: Vec::new(),
        };
        assert_eq!(path.call(INIT, &[]), 0);
        assert_eq!(path.call(OPEN, &[1, 0, 0, 0]), 1, "handle 1");
        path
    }

    fn call(&self, nid: &str, integers: &[u64]) -> u64 {
        let args = Guest {
            integers,
            memory: &self.memory,
        };
        let call = Call {
            backend: Backend::Lift,
            thread: 1,
            module: LIBRARY,
            nid,
            caller: 0,
            args: &args,
        };
        match self.registry.call(call) {
            Ok(Value::Integer(value)) => value,
            other => panic!("{nid}: {other:?}"),
        }
    }

    /// The `button_layout` / `button_map` table the pads' buttons go through.
    pub fn map(&self, layout: &str, map: &str) {
        let (table, bad, error) = input::formats::layout::build(layout, map);
        assert_eq!(bad, 0, "{error}");
        self.link.set_map(table);
    }

    /// Lets `source` take its next report, and moves every event it made to the guest pad.
    pub fn poll(&mut self, source: &mut Recorded) {
        source.poll(&self.link, &input::Output::default());
        while let Ok(event) = self.events.try_recv() {
            self.seen.push(event.clone());
            match event {
                input::Event::Button {
                    device,
                    button,
                    pressed,
                } => self.sources.button(&device, button, pressed),
                input::Event::Axes { device, axes } => self.sources.axes(&device, axes),
                input::Event::Disconnected { device } => self.sources.remove(&device),
                // As the front's `presses::motion`: straight to the host while focused.
                input::Event::Motion { motion, .. } => self.route.motion(motion),
                input::Event::Connected { .. } => {}
            }
            let snapshot = self.sources.snapshot();
            for button in snapshot.buttons.difference(&self.sent.buttons) {
                self.route.button(*button, true);
            }
            for button in self.sent.buttons.difference(&snapshot.buttons) {
                self.route.button(*button, false);
            }
            self.route.axes(snapshot.axes);
            self.sent = snapshot;
        }
    }

    /// `scePadRead`'s newest sample: the buttons word, the sticks and the triggers.
    pub fn read(&self) -> (u32, [u8; 4], [u8; 2]) {
        let data = self.newest();
        let buttons = u32::from_le_bytes(data[..4].try_into().expect("word"));
        (
            buttons,
            data[4..8].try_into().expect("sticks"),
            [data[8], data[9]],
        )
    }

    /// `scePadRead`'s newest sample, whole.
    pub fn newest(&self) -> Vec<u8> {
        let count = self.call(READ, &[1, BUFFER, SAMPLES as u64]) as usize;
        assert!(
            (1..=SAMPLES).contains(&count),
            "scePadRead answered {count}"
        );
        let memory = self.memory.lock().expect("memory");
        memory[(count - 1) * DATA..count * DATA].to_vec()
    }

    /// `scePadResetOrientation` on the open handle.
    pub fn reset_orientation(&self) {
        assert_eq!(self.call(RESET_ORIENTATION, &[1]), 0);
    }
}

/// What `scePadRead` should give: buttons, sticks, triggers.
pub type Read = (u32, [u8; 4], [u8; 2]);
pub const REST: Read = (0, [128; 4], [0; 2]);

/// Plays `steps` (a report each, from a source named `name`) through `path`, and checks the
/// guest after each one.
pub fn play_through(mut path: Path, name: &str, steps: Vec<(Report, Read)>) -> Path {
    let (reports, reads): (Vec<_>, Vec<_>) = steps.into_iter().unzip();
    let mut pad = Recorded::new(name, reports);
    for (index, wanted) in reads.into_iter().enumerate() {
        path.poll(&mut pad);
        assert_eq!(path.read(), wanted, "{name}, step {index}");
    }
    path
}
