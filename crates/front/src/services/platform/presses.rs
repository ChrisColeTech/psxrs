//! Buttons, sticks and triggers on their way to the host: real pads', and the control pipe's.

use std::sync::atomic::Ordering;

use input::Axes;
use input::formats::scripted::ScriptedAxes;

use super::message_loop::State;
use crate::model::control::Pressed;

/// What the control pipe's input is called.
const CONTROL: &str = "control";

/// The last real axes, and those the control pipe holds in their place.
#[derive(Default)]
pub struct PadAxes {
    real: Axes,
    scripted: ScriptedAxes,
}

/// A real pad's sticks or triggers moved.
pub fn real_axes(state: &mut State<'_>, device: &str, axes: Axes) {
    state.axes.real = axes;
    send_axes(state, device);
}

/// Presses or releases what the control pipe asks for, and gives its reply.
pub fn control(state: &mut State<'_>, pressed: &Pressed, down: bool) -> String {
    if !pressed.axes.is_empty() {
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
        button(state, CONTROL, *input, down);
    }
    let verb = if down { "pressed" } else { "released" };
    format!("{verb} {}\n", pressed.text(down))
}

fn send_axes(state: &mut State<'_>, device: &str) -> Axes {
    let axes = state.axes.scripted.over(state.axes.real);
    state.host.axes_changed(device, axes);
    count(state);
    axes
}

pub fn button(state: &mut State<'_>, device: &str, button: input::Button, pressed: bool) {
    state.host.button_changed(device, button, pressed);
    count(state);
    state.session.logger.line(&format!(
        "input: {device} {button} {}",
        if pressed { "pressed" } else { "released" }
    ));
}

fn count(state: &State<'_>) {
    let events = &state.session.status.input_events;
    events.fetch_add(1, Ordering::AcqRel);
}
