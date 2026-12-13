use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{HWND, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_F4};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, WM_SYSKEYDOWN};

use super::message_loop::State;

/// Alt+F4, which Windows' own handling turns into a close. As in nxrs, it is the only key
/// passed on: Alt alone or F10 would open the window menu and hold the keyboard.
pub fn is_alt_f4(message: u32, key: WPARAM) -> bool {
    message == WM_SYSKEYDOWN && key == usize::from(VK_F4)
}

pub fn focus(state: &mut State<'_>, focused: bool) {
    let modal = state.help || state.choice.active();
    if state.session.status.focused.load(Ordering::Acquire) == focused
        && state.axes.sources.focused == focused
        && state.axes.sources.modal == modal
    {
        return;
    }
    if !focused {
        state.choice.input.focus_lost();
    }
    super::presses::shield(state, focused, modal);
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

pub fn reconcile(hwnd: HWND, state: &mut State<'_>) {
    // SAFETY: read-only query of this UI thread's current keyboard focus, after activation returns.
    reconcile_with(state, || unsafe {
        GetFocus() == hwnd && GetForegroundWindow() == hwnd
    });
}

pub(super) fn reconcile_with(state: &mut State<'_>, observed: impl FnOnce() -> bool) {
    focus(state, observed());
}

#[cfg(test)]
#[path = "tests/input_events.rs"]
mod tests;
