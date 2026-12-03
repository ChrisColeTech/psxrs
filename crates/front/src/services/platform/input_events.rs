use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::WPARAM;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F4;
use windows_sys::Win32::UI::WindowsAndMessaging::WM_SYSKEYDOWN;

use super::message_loop::State;

/// Alt+F4, which Windows' own handling turns into a close. As in nxrs, it is the only key
/// passed on: Alt alone or F10 would open the window menu and hold the keyboard.
pub fn is_alt_f4(message: u32, key: WPARAM) -> bool {
    message == WM_SYSKEYDOWN && key == usize::from(VK_F4)
}

pub fn focus(state: &mut State<'_>, focused: bool) {
    super::presses::shield(state, focused, state.help);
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
    super::presses::keyboard(state, virtual_key, pressed);
}

#[cfg(test)]
#[path = "tests/input_events.rs"]
mod tests;
