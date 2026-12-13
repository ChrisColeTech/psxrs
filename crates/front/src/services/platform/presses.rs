//! Buttons, sticks and triggers on their way to the host: real pads', and the control pipe's.

use std::sync::atomic::Ordering;

use input::Axes;
use input::constants::{CONTROL, KEYBOARD};
use input::formats::scripted::ScriptedAxes;
use input::model::source_state::{Snapshot, Sources};

use super::{choice, message_loop::State};
use crate::model::control::Pressed;

/// Independent input sources and the control pipe's per-axis overrides.
#[derive(Default)]
pub struct PadAxes {
    scripted: ScriptedAxes,
    pub sources: Sources,
    pub sent: Snapshot,
    pub keyboard: input::formats::keyboard::Keyboard,
}

/// A real pad's sticks or triggers moved.
pub fn real_axes(state: &mut State<'_>, device: &str, axes: Axes) {
    let active = state.choice.active();
    if state.choice.input.suppress_axes(device, axes, active) {
        return;
    }
    state.axes.sources.axes(device, axes);
    send_axes(state, device);
}

/// A real pad's sensors, while the game has the input (the same rule as its buttons).
pub fn motion(state: &mut State<'_>, device: &str, motion: input::Motion) {
    if state.axes.sources.focused && !state.axes.sources.modal {
        state.host.motion_changed(device, motion);
    }
}

/// Presses or releases what the control pipe asks for, and gives its reply.
pub fn control(state: &mut State<'_>, pressed: &Pressed, down: bool) -> String {
    if !state.choice.active() && !pressed.axes.is_empty() {
        match down {
            true => state.axes.scripted.hold(&pressed.axes),
            false => state.axes.scripted.release(&pressed.axes),
        }
        let axes = send_axes(state, CONTROL);
        state.session.logger.line(&format!(
            "input: {CONTROL} axes left {},{} right {},{} L2 {} R2 {}",
            axes.left.0, axes.left.1, axes.right.0, axes.right.1, axes.l2, axes.r2
        ));
    }
    for input in &pressed.buttons {
        let source = if pressed.axes.is_empty() && pressed.buttons.len() == 1 {
            choice::Source::Control
        } else {
            choice::Source::Chord
        };
        if !choice::button(state, CONTROL, *input, down, source) {
            deliver(state, CONTROL, *input, down);
        }
    }
    let verb = if down { "pressed" } else { "released" };
    format!("{verb} {}\n", pressed.text(down))
}

fn send_axes(state: &mut State<'_>, device: &str) -> Axes {
    let mut snapshot = state.axes.sources.snapshot();
    if !state.axes.sources.modal {
        snapshot.axes = state.axes.scripted.over(snapshot.axes);
    }
    for button in snapshot.buttons.difference(&state.axes.sent.buttons) {
        state.host.button_changed(device, *button, true);
    }
    for button in state.axes.sent.buttons.difference(&snapshot.buttons) {
        state.host.button_changed(device, *button, false);
    }
    let axes = snapshot.axes;
    state.host.axes_changed(device, axes);
    state.axes.sent = snapshot;
    count(state);
    axes
}

pub fn button(state: &mut State<'_>, device: &str, button: input::Button, pressed: bool) {
    if !choice::button(state, device, button, pressed, choice::Source::Pad) {
        deliver(state, device, button, pressed);
    }
}

fn deliver(state: &mut State<'_>, device: &str, button: input::Button, pressed: bool) {
    state.axes.sources.button(device, button, pressed);
    send_axes(state, device);
    count(state);
    state.session.logger.line(&format!(
        "input: {device} {button} {}",
        if pressed { "pressed" } else { "released" }
    ));
}

pub fn keyboard(state: &mut State<'_>, key: u32, down: bool) {
    self::key(state, key, down, false);
}

pub fn key(state: &mut State<'_>, key: u32, down: bool, control: bool) {
    if choice::key(state, key, down, control) {
        return;
    }
    if !state.axes.sources.focused || state.axes.sources.modal {
        return;
    }
    let snapshot = state.axes.keyboard.key(key, down);
    state.axes.sources.remove(KEYBOARD);
    for button in snapshot.buttons {
        state.axes.sources.button(KEYBOARD, button, true);
    }
    state.axes.sources.axes(KEYBOARD, snapshot.axes);
    send_axes(state, KEYBOARD);
}

pub(super) fn neutral(state: &mut State<'_>) {
    state.axes.scripted = ScriptedAxes::default();
    state.axes.sources.remove(CONTROL);
    shield(state, state.axes.sources.focused, true);
}

pub fn shield(state: &mut State<'_>, focused: bool, modal: bool) {
    state.axes.sources.focused = focused;
    state.axes.sources.modal = modal;
    state.axes.sources.release_physical();
    state.axes.keyboard.clear();
    send_axes(state, KEYBOARD);
    if modal {
        state.host.touch_changed(0, 0, false);
        state
            .session
            .status
            .touch_down
            .store(false, Ordering::Release);
    }
}

pub fn disconnect(state: &mut State<'_>, device: &str) {
    state.choice.input.disconnect(device);
    state.axes.sources.remove(device);
    send_axes(state, device);
}

fn count(state: &State<'_>) {
    let events = &state.session.status.input_events;
    events.fetch_add(1, Ordering::AcqRel);
}
