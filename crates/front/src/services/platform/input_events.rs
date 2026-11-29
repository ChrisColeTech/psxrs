use std::sync::atomic::Ordering;

use super::message_loop::State;

pub fn focus(state: &mut State<'_>, focused: bool) {
    state.host.focus_changed(focused);
    state
        .session
        .status
        .focused
        .store(focused, Ordering::Release);
    state
        .session
        .logger
        .line(&format!("window: focused {}", u8::from(focused)));
}

pub fn keyboard(state: &mut State<'_>, virtual_key: u32, pressed: bool) {
    if let Some(button) = psxrs_input::formats::keyboard::button(virtual_key) {
        state.host.button_changed("keyboard", button, pressed);
        state
            .session
            .status
            .input_events
            .fetch_add(1, Ordering::AcqRel);
        state.session.logger.line(&format!(
            "input: keyboard {button} {}",
            if pressed { "pressed" } else { "released" }
        ));
    }
}
