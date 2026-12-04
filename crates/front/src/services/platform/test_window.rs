//! A test run's window, as nxrs's (`window.rs` `test_run_drops`, `NXRS_NO_ACTIVATE`): the same
//! window as normal play, shown without taking the focus, whose key and mouse messages are
//! dropped before the game sees them (Alt+F4 still closes it). Everything else — the caption,
//! moving, minimising, maximising, resizing, z-order and activation — is Windows' own.

use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F4;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::message_loop::State;

/// Whether a test run drops this message: a key or mouse message, except Alt+F4 (which closes
/// the window as the close button does).
fn drops(message: u32, wparam: WPARAM) -> bool {
    match message {
        WM_SYSKEYDOWN => wparam as u32 != u32::from(VK_F4),
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR | WM_DEADCHAR
        | WM_SYSDEADCHAR | WM_INPUT => true,
        _ => (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&message),
    }
}

/// The extended style and style of a run's window: a test run's is the same as normal play's.
pub fn styles(_test: bool) -> (u32, u32) {
    (0, WS_OVERLAPPEDWINDOW)
}

/// Shows a test run's window without taking the focus from whoever works at the PC.
pub fn show(hwnd: HWND) {
    // SAFETY: hwnd is the live shell window on its own thread; no pointer is passed.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
}

/// A test run's answer to a message it drops; None for every other message.
pub fn message(
    hwnd: HWND,
    state: &State<'_>,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    let test = state.session.test.as_ref()?;
    if !drops(message, wparam) {
        return None;
    }
    // A counter only (`status` test_run_used): it never stops a run.
    test.note_use();
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Ordering::Relaxed) {
        state.session.logger.line(&format!(
            "test run: a key or mouse message dropped (message {message:#06x})"
        ));
    }
    if message == WM_INPUT {
        // SAFETY: Windows' own handling of the message it sent, with its own arguments.
        return Some(unsafe { DefWindowProcW(hwnd, message, wparam, lparam) });
    }
    Some(0)
}

/// `status` for a test run: the lines it adds, and whether the window has the focus now.
pub fn status(hwnd: HWND, state: &State<'_>) -> String {
    let test = state.session.test.as_ref();
    let focused = &state.session.status.focused;
    if test.is_some() && !focused.load(Ordering::Acquire) {
        // SAFETY: a plain query of the system's foreground window.
        let front = unsafe { GetForegroundWindow() };
        focused.store(front == hwnd, Ordering::Release);
    }
    test.map_or_else(String::new, |test| test.status(hwnd as isize))
}

#[cfg(test)]
#[path = "tests/test_window.rs"]
mod tests;
