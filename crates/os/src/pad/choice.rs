//! The prompt and the guest's visible input share one lock. Never retain a guest pointer.
use super::{PadAxes, PadInput, PadSample, Shared};
use std::sync::{MutexGuard, PoisonError};

#[derive(Default)]
pub(super) struct Gate {
    enabled: bool,
    closed: bool,
    generation: u64,
    running: bool,
    cancel: bool,
    selected: Option<bool>,
    buttons: u32,
    axes: bool,
    touch: bool,
}

impl Shared {
    fn reset_samples(&mut self) {
        self.history.clear();
        self.now.motion = Default::default();
        self.motion_at = None;
        self.now.micros = crate::startup_process_time::process_micros();
        self.choice.buttons = self.now.buttons;
        self.choice.axes = self.now.axes != PadAxes::default();
        self.choice.touch = self.now.touch.is_some();
    }

    pub(super) fn visible(&mut self) -> PadSample {
        let mut sample = self.now;
        let gate = &mut self.choice;
        if gate.running || gate.closed {
            return PadSample {
                connected: sample.connected,
                micros: sample.micros,
                ..Default::default()
            };
        }
        gate.buttons &= sample.buttons;
        sample.buttons &= !gate.buttons;
        gate.axes &= sample.axes != PadAxes::default();
        if gate.axes {
            sample.axes = PadAxes::default();
        }
        gate.touch &= sample.touch.is_some();
        if gate.touch {
            sample.touch = None;
        }
        sample
    }
}

impl PadInput {
    fn controls(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Called once by an interactive consumer before starting the run.
    pub fn enable_save_choices(&self) -> bool {
        let mut pad = self.controls();
        if pad.choice.closed || pad.choice.enabled {
            return false;
        }
        pad.choice.enabled = true;
        true
    }

    pub(crate) fn choices_enabled(&self) -> bool {
        self.controls().choice.enabled
    }

    pub(crate) fn open_choice(&self, cancel: bool) -> bool {
        let mut pad = self.controls();
        let gate = &mut pad.choice;
        if !gate.enabled || gate.closed || gate.running {
            return false;
        }
        let Some(next) = gate.generation.checked_add(1) else {
            return false;
        };
        gate.generation = next;
        gate.running = true;
        gate.cancel = cancel;
        gate.selected = None;
        pad.reset_samples();
        true
    }

    /// Active new-slot prompt: generation and availability of Back.
    pub fn save_choice(&self) -> Option<(u64, bool)> {
        let pad = self.controls();
        let gate = &pad.choice;
        gate.running.then_some((gate.generation, gate.cancel))
    }

    pub fn answer_save_choice(&self, generation: u64, row: Option<usize>) -> bool {
        let mut pad = self.controls();
        let gate = &mut pad.choice;
        if !gate.running || gate.generation != generation {
            return false;
        }
        gate.selected = match row {
            Some(0) => Some(true),
            None if gate.cancel => Some(false),
            _ => return false,
        };
        gate.running = false;
        pad.reset_samples();
        true
    }

    pub(crate) fn choice_state(&self) -> Option<(bool, Option<bool>)> {
        let pad = self.controls();
        (!pad.choice.closed).then_some((pad.choice.running, pad.choice.selected))
    }

    pub(crate) fn end_choice(&self) {
        let mut pad = self.controls();
        if pad.choice.running {
            pad.reset_samples();
        }
        pad.choice.running = false;
        pad.choice.selected = None;
    }

    /// Invalidate even a non-cancelable or already answered generation on shutdown.
    pub fn close_save_choices(&self) {
        let mut pad = self.controls();
        if pad.choice.enabled {
            pad.choice.closed = true;
            pad.choice.running = false;
            pad.choice.selected = None;
            pad.reset_samples();
        }
    }
}

#[cfg(test)]
#[path = "tests/choice.rs"]
mod tests;
