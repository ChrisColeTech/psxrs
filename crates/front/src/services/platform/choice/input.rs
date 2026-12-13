//! Raw holds survive neutralization of the guest's merged snapshot.
use super::{State, poll};
use ::input::constants::{CENTRE, CONTROL, STICK_DEAD_ZONE};
use ::input::{Axes, Button, formats::keyboard};
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct Holds {
    buttons: HashSet<(String, Button)>,
    keys: HashSet<(bool, u32)>,
    held_axes: HashSet<String>,
    displaced: HashSet<String>,
}

impl Holds {
    pub(super) fn released(&self) -> bool {
        self.buttons.is_empty() && self.keys.is_empty()
    }

    pub fn focus_lost(&mut self) {
        // Win32 can send the corresponding key-up to another application.
        self.keys.retain(|(control, _)| *control);
    }

    pub fn disconnect(&mut self, device: &str) {
        self.buttons.retain(|(source, _)| source != device);
        self.held_axes.remove(device);
        self.displaced.remove(device);
    }

    pub(super) fn shield(&mut self) {
        self.displaced.clone_from(&self.held_axes);
    }

    /// Axis reports contain the whole device. Do not resurrect a stick held across dismissal.
    pub fn suppress_axes(&mut self, device: &str, axes: Axes, active: bool) -> bool {
        let centered =
            |value: u8| u16::from(value.abs_diff(CENTRE)) * 256 < STICK_DEAD_ZONE.unsigned_abs();
        if centered(axes.left.0)
            && centered(axes.left.1)
            && centered(axes.right.0)
            && centered(axes.right.1)
            && axes.l2 == 0
            && axes.r2 == 0
        {
            self.held_axes.remove(device);
            self.displaced.remove(device);
        } else {
            self.held_axes.insert(device.to_owned());
            if active {
                self.displaced.insert(device.to_owned());
            }
        }
        active || self.displaced.contains(device)
    }
}

pub(crate) fn button(
    state: &mut State<'_>,
    device: &str,
    button: Button,
    down: bool,
    single: bool,
) -> bool {
    poll(state);
    let id = (device.to_owned(), button);
    let fresh = state.choice.input.released();
    if !down {
        state.choice.input.buttons.remove(&id);
    } else if state.choice.input.buttons.insert(id)
        && fresh
        && single
        && (device == CONTROL || state.axes.sources.focused)
    {
        edge(state, button);
    }
    state.choice.active()
}

pub(crate) fn key(state: &mut State<'_>, code: u32, down: bool, control: bool) -> bool {
    poll(state);
    if !keyboard::drives(code) {
        return state.choice.active();
    }
    let id = (control, code);
    let fresh = state.choice.input.released();
    if !down {
        state.choice.input.keys.remove(&id);
    } else if (control || state.axes.sources.focused)
        && state.choice.input.keys.insert(id)
        && fresh
        && let Some(button) = keyboard::button(code)
    {
        edge(state, button);
    }
    state.choice.active()
}

fn edge(state: &mut State<'_>, button: Button) {
    let choice = &mut state.choice;
    if !choice.armed || !choice.visible || state.help || state.close_started.is_some() {
        return;
    }
    let Some(prompt) = &choice.prompt else { return };
    let generation = prompt.generation;
    let answer = match button {
        Button::Up | Button::Down => {
            let last = prompt.rows.len() - 1;
            choice.row = if button == Button::Up {
                choice.row.checked_sub(1).unwrap_or(last)
            } else {
                (choice.row + 1) % prompt.rows.len()
            };
            choice.hide();
            return;
        }
        Button::Cross => Some(choice.row),
        Button::Circle if prompt.can_cancel => None,
        _ => return,
    };
    choice.armed = false;
    let accepted = state.host.answer_choice(generation, answer);
    state.session.logger.line(&format!(
        "choice: generation {generation} row {answer:?} accepted {accepted}"
    ));
    poll(state);
}
