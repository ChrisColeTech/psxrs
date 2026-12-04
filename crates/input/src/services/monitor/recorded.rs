//! A pad played back from its reports: each poll takes the next report and passes it through
//! the same parsers and change tracking as the live sources (`Link::sony_report`,
//! `Link::xinput_state`), so what reaches the event channel is what a pad sending those bytes
//! would have produced. Opens no device; for proving the input path without a person at a pad.

use std::collections::VecDeque;

use super::{Held, Link, PadSource};
use crate::formats::xinput::Gamepad;
use crate::model::{Axes, Output};

/// One thing a pad did, as its live source reads it.
#[derive(Clone, Debug)]
pub enum Report {
    /// An input report of a DualSense or DualShock 4 (`formats::sony` model and transport).
    Sony {
        model: u8,
        transport: u8,
        bytes: Vec<u8>,
    },
    /// One `XInputGetState` answer.
    Xinput(Gamepad),
    /// The pad went away.
    Gone,
}

pub struct Recorded {
    name: String,
    reports: VecDeque<Report>,
    held: Option<Held>,
}

impl Recorded {
    pub fn new(name: &str, reports: impl IntoIterator<Item = Report>) -> Self {
        Self {
            name: name.to_owned(),
            reports: reports.into_iter().collect(),
            held: None,
        }
    }
}

impl PadSource for Recorded {
    fn poll(&mut self, link: &Link, _wanted: &Output) {
        let Some(report) = self.reports.pop_front() else {
            return;
        };
        if matches!(report, Report::Gone) {
            if self.held.take().is_some() {
                link.disconnected(&self.name);
            }
            return;
        }
        let held = self.held.get_or_insert_with(|| {
            link.connected(&self.name);
            (0, Axes::default())
        });
        match &report {
            Report::Sony {
                model,
                transport,
                bytes,
            } => link.sony_report(&self.name, (*model, *transport), bytes, held),
            Report::Xinput(gamepad) => link.xinput_state(&self.name, gamepad, held),
            Report::Gone => {}
        }
    }

    /// A recording has no motors.
    fn deliver(&mut self, _output: &Output) {}
}
