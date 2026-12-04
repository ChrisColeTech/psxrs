//! A test run's window: shown normally (on the desktop, with a taskbar button, so the owner can
//! watch it), never activated by the run, and deaf to the keyboard and mouse except for closing
//! it. nxrs's `NXRS_NO_ACTIVATE` only shows its window without taking the focus; this also
//! covers everything after that.

use std::sync::atomic::Ordering;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::input_events;
use super::message_loop::State;

/// What becomes of a message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Rule {
    /// As in any other run.
    Usual,
    /// Windows' own handling alone.
    Windows,
    /// Nothing happens, and this is the answer.
    Answer(LRESULT),
    /// A change of place, as asked, but without activation.
    NoActivate,
}

fn rule(message: u32, wparam: WPARAM) -> Rule {
    match message {
        // the answer is "do not activate" for a pen or touch (PA_NOACTIVATE) too
        WM_MOUSEACTIVATE | WM_POINTERACTIVATE => Rule::Answer(MA_NOACTIVATE as LRESULT),
        WM_WINDOWPOSCHANGING => Rule::NoActivate,
        WM_SYSKEYDOWN if input_events::is_alt_f4(message, wparam) => Rule::Windows,
        WM_KEYFIRST..=WM_KEYLAST | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_CONTEXTMENU => {
            Rule::Answer(0)
        }
        WM_LBUTTONDOWN..=WM_MBUTTONDBLCLK | WM_XBUTTONDOWN..=WM_XBUTTONDBLCLK => Rule::Answer(0),
        // a press on the caption would activate the window, so only the close button's counts
        WM_NCLBUTTONDOWN | WM_NCLBUTTONUP if wparam == HTCLOSE as usize => Rule::Windows,
        WM_NCLBUTTONDOWN..=WM_NCMBUTTONDBLCLK | WM_NCXBUTTONDOWN..=WM_NCXBUTTONDBLCLK => {
            Rule::Answer(0)
        }
        // no minimise, maximise, move, size or window menu
        WM_SYSCOMMAND if wparam & 0xfff0 == SC_CLOSE as usize => Rule::Windows,
        WM_SYSCOMMAND => Rule::Answer(0),
        _ => Rule::Usual,
    }
}

/// Whether a message shows that somebody used the window: a press, a key, a window command or
/// the focus. The pointer passing over it, or a wheel turned there, is not use.
fn is_use(message: u32) -> bool {
    matches!(
        message,
        WM_SETFOCUS
            | WM_KEYDOWN
            | WM_SYSKEYDOWN
            | WM_SYSCOMMAND
            | WM_LBUTTONDOWN
            | WM_RBUTTONDOWN
            | WM_MBUTTONDOWN
            | WM_XBUTTONDOWN
            | WM_NCLBUTTONDOWN
            | WM_NCRBUTTONDOWN
            | WM_NCMBUTTONDOWN
            | WM_NCXBUTTONDOWN
    )
}

/// The extended style and style of a run's window. A test run's can't be activated by a click
/// (`WS_EX_NOACTIVATE`), but keeps a taskbar button (`WS_EX_APPWINDOW`, which a no-activate
/// window otherwise loses) and has a close button but no others (owner, 2026-12-04: the owner
/// watches test runs; only their input is blocked).
pub fn styles(test: bool) -> (u32, u32) {
    match test {
        true => (WS_EX_NOACTIVATE | WS_EX_APPWINDOW, WS_CAPTION | WS_SYSMENU),
        false => (0, WS_OVERLAPPEDWINDOW),
    }
}

/// Where and how a test run's window is first shown: on top of the others, as a new window is,
/// visible, and never activated.
fn show_place() -> (HWND, u32) {
    (
        HWND_TOP,
        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    )
}

/// Shows the window without activating it. Not `ShowWindow`: its first call can follow the
/// process's start-up settings instead of what it was asked.
pub fn show(hwnd: HWND) {
    let (after, flags) = show_place();
    // SAFETY: hwnd is the live shell window on its own thread; no pointer is passed.
    unsafe { SetWindowPos(hwnd, after, 0, 0, 0, 0, flags) };
}

/// A test run's answer to a message, when it is not handled as usual.
pub fn message(
    hwnd: HWND,
    state: &State<'_>,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    let test = state.session.test.as_ref()?;
    if is_use(message) {
        let count = test.note_use();
        let logger = &state.session.logger;
        logger.line(&format!(
            "test run: the window was used ({count}): message {message:#06x}"
        ));
    }
    match rule(message, wparam) {
        Rule::Usual if message == WM_TIMER => unminimise(hwnd),
        Rule::Usual => {}
        Rule::Answer(answer) => return Some(answer),
        Rule::NoActivate => {
            // SAFETY: lparam is the WINDOWPOS of WM_WINDOWPOSCHANGING, which may be changed.
            let place = unsafe { &mut *(lparam as *mut WINDOWPOS) };
            place.flags |= SWP_NOACTIVATE;
            // SAFETY: Windows' own handling of the message it sent, with its own arguments.
            return Some(unsafe { DefWindowProcW(hwnd, message, wparam, lparam) });
        }
        // SAFETY: as above.
        Rule::Windows => return Some(unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }),
    }
    None
}

/// A minimised window has no area to show frames in: puts it back, without activation. The
/// swapchain then fits it again by itself.
fn unminimise(hwnd: HWND) {
    // SAFETY: hwnd is the live shell window on its own thread; the placement has its size set.
    unsafe {
        if IsIconic(hwnd) == 0 {
            return;
        }
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) != 0 {
            placement.showCmd = SW_SHOWNOACTIVATE as u32;
            SetWindowPlacement(hwnd, &placement);
        }
    }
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
