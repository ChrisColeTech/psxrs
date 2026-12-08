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
        } => state.host.button_changed(device, *button, *pressed),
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
