use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW, MSG, PostMessageW,
    PostQuitMessage, SetWindowLongPtrW, WM_CLOSE, WM_DESTROY, WM_DEVICECHANGE, WM_DPICHANGED,
    WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_NCCREATE, WM_PAINT, WM_SETFOCUS, WM_SIZE, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_TIMER,
};

use super::{
    actions, commands, fullscreen, help_window, input_events, paint, sizing, test_window, title,
};
use crate::model::{FrontHost, Key, Shows};
use crate::services::icon::Image;

pub struct State<'a> {
    pub host: &'a mut dyn FrontHost,
    pub session: &'a mut crate::services::session::Session,
    pub image: &'a Image,
    /// the line under the icon, and the host's run state under it (`FrontHost::run_state`)
    pub details: String,
    pub run_state: Option<String>,
    pub config: config::Config,
    pub restore: Option<fullscreen::Restore>,
    pub resizing: bool,
    pub error: Option<String>,
    pub help: bool,
    pub help_window: HWND,
    pub feedback: String,
    pub cap_effective: Option<u32>,
    pub last_metrics: f64,
    pub title: title::Title,
    /// What the window showed at the last tick.
    pub shows: Shows,
    pub axes: super::presses::PadAxes,
    pub choice: super::choice::Choice,
    pub close_started: Option<std::time::Instant>,
}

pub fn run(state: &mut State<'_>) -> Result<(), String> {
    // SAFETY: MSG is initialized by GetMessageW, and dispatch is limited to this thread's window.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        loop {
            let result = windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW(
                &mut message,
                ptr::null_mut(),
                0,
                0,
            );
            if result == -1 {
                return Err(crate::constants::window::WINDOW_ERROR.to_string());
            }
            if result == 0 {
                return state.error.take().map_or(Ok(()), Err);
            }
            windows_sys::Win32::UI::WindowsAndMessaging::TranslateMessage(&message);
            windows_sys::Win32::UI::WindowsAndMessaging::DispatchMessageW(&message);
        }
    }
}

pub unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(message, WM_SETFOCUS | WM_KILLFOCUS) {
        // SAFETY: EnableWindow/SetFocus may synchronously re-enter while State is borrowed by
        // a host action. Post only scalar data; reconcile after that outer action has returned.
        unsafe {
            PostMessageW(
                hwnd,
                crate::constants::actions::FOCUS_SYNC,
                message as usize,
                0,
            )
        };
        return 0;
    }
    if message == WM_NCCREATE {
        // SAFETY: lparam is CREATESTRUCTW for WM_NCCREATE, and lpCreateParams is State from run().
        unsafe {
            let create = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
    }
    // SAFETY: GWLP_USERDATA is either zero before WM_NCCREATE or the live State pointer set above.
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State<'static> };
    if state.is_null() {
        // SAFETY: forwarding messages before state attachment is required by Win32.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    // SAFETY: State lives on run()'s stack until this window has received WM_DESTROY.
    let state = unsafe { &mut *state };
    if let Some(answer) = test_window::message(hwnd, state, message, wparam, lparam) {
        return answer;
    }
    if matches!(message, WM_SIZE | WM_DPICHANGED) && state.choice.pending() {
        state.choice.hide();
    }
    match message {
        crate::constants::actions::FOCUS_SYNC => {
            // Retain quiet-run focus-use accounting for the original native message.
            let _ = test_window::message(hwnd, state, wparam as u32, 0, 0);
            if wparam as u32 == WM_KILLFOCUS {
                input_events::focus(state, false);
            }
            input_events::reconcile(hwnd, state);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if !input_events::is_alt_f4(message, wparam) => {
            key_down(hwnd, state, wparam as u16, message == WM_SYSKEYDOWN, lparam)
        }
        WM_KEYUP | WM_SYSKEYUP => input_events::keyboard(state, wparam as u32, false),
        WM_SIZE if state.restore.is_none() && !state.resizing && !state.help => {
            sizing::resize(state, lparam)
        }
        crate::constants::actions::HELP_CLOSED => help_window::closed(hwnd, state),
        // the panel's text follows the screen's scale
        WM_DPICHANGED => commands::repaint(hwnd),
        WM_TIMER => commands::tick(hwnd, state),
        // A device arrived or left: the pads are scanned now (nxrs `device_changed`). A test
        // run reads no pad, so its monitor has nothing to scan.
        WM_DEVICECHANGE => {
            state.session.monitor.rescan();
            // SAFETY: the default procedure answers the change notification as Windows expects.
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        title::MESSAGE => title::show(hwnd, &state.title),
        WM_PAINT => {
            let run = state.run_state.as_deref().unwrap_or("");
            let content = paint::Content {
                image: state.image,
                help: false,
                lines: [&state.details, run],
            };
            let painted = paint::window(hwnd, &content);
            if state.close_started.is_none()
                && state.shows.takes_panel()
                && let Some(panel) = painted
            {
                state.host.show_panel(panel);
            }
        }
        WM_CLOSE => {
            state.host.key_down(Key::Close);
            super::closing::request(state);
        }
        WM_DESTROY => {
            // SAFETY: called on the shell window's owning message-loop thread.
            unsafe { PostQuitMessage(0) };
        }
        _ => {
            // SAFETY: unhandled messages are delegated to Win32's default procedure.
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
    }
    0
}

fn key_down(hwnd: HWND, state: &mut State<'_>, key: u16, system: bool, lparam: LPARAM) {
    // In particular F3 must not block the UI on the presenter while close drains WSI.
    if lparam & crate::constants::actions::REPEAT_BIT != 0 || state.close_started.is_some() {
        return;
    }
    if state.help {
        if crate::model::actions::dismiss_help(key, false) {
            actions::execute(hwnd, state, crate::model::actions::Action::Help);
        }
        return;
    }
    super::choice::poll(state);
    if key == VK_ESCAPE {
        state.host.key_down(Key::Escape);
        super::closing::request(state);
    } else if let Some(action) = crate::model::actions::key(key, system, false) {
        actions::execute(hwnd, state, action);
    } else {
        input_events::keyboard(state, u32::from(key), true);
    }
}
