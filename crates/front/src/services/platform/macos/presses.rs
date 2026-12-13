//! The control socket's input route on macOS: buttons and the scripted axes reach the host
//! through `FrontHost`, exactly as the Win32 `presses.rs` routes them. Real pads and the AppKit
//! keyboard land with the input layer (M4); this hosts no pad source.

use std::sync::atomic::Ordering;

use super::message_loop::State;
use crate::model::control::Pressed;

pub fn event(state: &mut State<'_>, event: &input::Event) {
    match event {
        input::Event::Connected { device } => {
            state
                .session
                .logger
                .line(&format!("input: {device} connected"));
        }
        input::Event::Disconnected { device } => {
            state
                .session
                .logger
                .line(&format!("input: {device} disconnected"));
        }
        input::Event::Button {
            device,
            button,
            pressed,
        } => {
            state.choice.button(device, *button, *pressed);
            state.host.button_changed(device, *button, *pressed);
        }
        input::Event::Axes { device, axes } => state.host.axes_changed(device, *axes),
        input::Event::Motion { device, motion } => state.host.motion_changed(device, *motion),
    }
}

/// The control socket's `press`/`release`: buttons and the scripted axes through the host.
pub fn press(state: &mut State<'_>, pressed: &Pressed, down: bool) -> String {
    let control = input::constants::CONTROL;
    if !pressed.axes.is_empty() {
        match down {
            true => state.scripted.hold(&pressed.axes),
            false => state.scripted.release(&pressed.axes),
        }
        let axes = state.scripted.over(input::Axes::default());
        state.host.axes_changed(control, axes);
    }
    for button in &pressed.buttons {
        state.choice.button(control, *button, down);
        state.host.button_changed(control, *button, down);
        state.session.logger.line(&format!(
            "input: {control} {button} {}",
            if down { "pressed" } else { "released" }
        ));
    }
    state
        .session
        .status
        .input_events
        .fetch_add(1, Ordering::AcqRel);
    let verb = if down { "pressed" } else { "released" };
    format!("{verb} {}\n", pressed.text(down))
}

pub fn touch(state: &mut State<'_>, x: u32, y: u32, pressed: bool) -> String {
    state.host.touch_changed(x, y, pressed);
    state
        .session
        .status
        .touch_down
        .store(pressed, Ordering::Release);
    state
        .session
        .status
        .input_events
        .fetch_add(1, Ordering::AcqRel);
    state.session.logger.line(&format!(
        "input: control touch {} {x} {y}",
        if pressed { "pressed" } else { "released" }
    ));
    format!("touch {} {x} {y}\n", if pressed { "down" } else { "up" })
}

/// An AppKit key event (an Apple virtual key code) on its way to the keyboard grammar: mapped to
/// the canonical key `formats/keyboard.rs` already understands, then held, or released.
pub fn app_key(state: &mut State<'_>, key_code: u16, down: bool) {
    let Some(key) = input::formats::keyboard::macos(key_code) else {
        return;
    };
    keyboard(state, key, down);
}

/// A control `key`: the Apple key code the window's keyboard would deliver for it, sent through
/// `app_key`, so the AppKit mapping is the one a real key takes.
pub fn control_key(state: &mut State<'_>, key: u32, down: bool) -> String {
    let Some(code) = input::formats::keyboard::apple_code(key) else {
        return format!("error: key {key:#04x} has no key on the Mac keyboard\n");
    };
    app_key(state, code, down);
    let reply = crate::services::control::key::reply(key, down);
    state
        .session
        .logger
        .line(&format!("input: control {}", reply.trim_end()));
    reply
}

/// A control `motion`: one sensor reading, to the host as a pad with sensors sends it.
pub fn control_motion(state: &mut State<'_>, motion: input::Motion) -> String {
    state.host.motion_changed(input::constants::CONTROL, motion);
    state
        .session
        .status
        .input_events
        .fetch_add(1, Ordering::AcqRel);
    let reply = crate::services::control::motion::reply(&motion);
    state
        .session
        .logger
        .line(&format!("input: control {}", reply.trim_end()));
    reply
}

/// Holds or releases one keyboard key and sends what changed to the host, as the Win32 path does.
pub fn keyboard(state: &mut State<'_>, key: u32, down: bool) {
    let snapshot = state.keyboard.key(key, down);
    for button in snapshot.buttons.difference(&state.keyboard_sent.buttons) {
        state
            .choice
            .button(input::constants::KEYBOARD, *button, true);
        state
            .host
            .button_changed(input::constants::KEYBOARD, *button, true);
    }
    for button in state.keyboard_sent.buttons.difference(&snapshot.buttons) {
        state
            .choice
            .button(input::constants::KEYBOARD, *button, false);
        state
            .host
            .button_changed(input::constants::KEYBOARD, *button, false);
    }
    state
        .host
        .axes_changed(input::constants::KEYBOARD, snapshot.axes);
    state.keyboard_sent = snapshot;
    state
        .session
        .status
        .input_events
        .fetch_add(1, Ordering::AcqRel);
}
