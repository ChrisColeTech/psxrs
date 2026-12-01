use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_F1, VK_F3, VK_F11};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, MSG,
    PostQuitMessage, SetWindowLongPtrW, WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS,
    WM_NCCREATE, WM_PAINT, WM_SETFOCUS, WM_SIZE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};

use super::{commands, fullscreen, input_events, paint, test_window, title};
use crate::model::{FrontHost, Key, events};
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
    pub last_metrics: f64,
    pub title: title::Title,
}

pub fn initial_fullscreen(hwnd: HWND, state: &mut State<'_>) {
    if state.config.fullscreen {
        state.resizing = true;
        match fullscreen::enter(hwnd) {
            Ok(restore) => state.restore = Some(restore),
            Err(error) => state.error = Some(error),
        }
        state.resizing = false;
    }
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
    match message {
        WM_SETFOCUS => input_events::focus(state, true),
        WM_KILLFOCUS => input_events::focus(state, false),
        WM_KEYDOWN | WM_SYSKEYDOWN if !input_events::is_alt_f4(message, wparam) => {
            key_down(hwnd, state, wparam as u16, message == WM_SYSKEYDOWN)
        }
        WM_KEYUP | WM_SYSKEYUP => input_events::keyboard(state, wparam as u32, false),
        WM_SIZE if state.restore.is_none() && !state.resizing => resize(state, lparam),
        WM_TIMER => commands::tick(hwnd, state),
        title::MESSAGE => title::show(hwnd, &state.title),
        WM_PAINT => {
            let lines = [
                state.details.as_str(),
                state.run_state.as_deref().unwrap_or(""),
            ];
            paint::window(hwnd, state.image, state.help, &lines);
        }
        WM_CLOSE => {
            events::key(state.host, Key::Close);
            state
                .session
                .status
                .closing
                .store(true, std::sync::atomic::Ordering::Release);
            // SAFETY: hwnd is the live shell window receiving WM_CLOSE.
            unsafe { DestroyWindow(hwnd) };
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

fn key_down(hwnd: HWND, state: &mut State<'_>, key: u16, system: bool) {
    if key == VK_ESCAPE {
        events::key(state.host, Key::Escape);
        // SAFETY: hwnd is live while processing its key message.
        unsafe { DestroyWindow(hwnd) };
    } else if key == VK_F1 {
        events::key(state.host, Key::F1);
        commands::toggle_help(hwnd, state);
    } else if key == VK_F3 {
        events::key(state.host, Key::F3);
        commands::hotkey_capture(hwnd, state);
    } else if key == VK_F11 {
        events::key(state.host, Key::F11);
        toggle(hwnd, state);
    } else if key == b'\r' as u16 && system {
        events::key(state.host, Key::AltEnter);
        toggle(hwnd, state);
    } else {
        input_events::keyboard(state, u32::from(key), true);
    }
}

fn toggle(hwnd: HWND, state: &mut State<'_>) {
    if let Some(restore) = state.restore.take() {
        state.resizing = true;
        fullscreen::leave(hwnd, &restore);
        state.resizing = false;
        state.config.fullscreen = false;
        state
            .session
            .status
            .fullscreen
            .store(false, std::sync::atomic::Ordering::Release);
    } else {
        state.resizing = true;
        match fullscreen::enter(hwnd) {
            Ok(restore) => {
                state.restore = Some(restore);
                state.config.fullscreen = true;
                state
                    .session
                    .status
                    .fullscreen
                    .store(true, std::sync::atomic::Ordering::Release);
            }
            Err(error) => state.error = Some(error),
        }
        state.resizing = false;
    }
}

fn resize(state: &mut State<'_>, lparam: LPARAM) {
    let packed = lparam as u32;
    let width = packed & 0xffff;
    let height = packed >> 16;
    if width > 0 && height > 0 {
        state.config.width = width;
        state.config.height = height;
        state
            .session
            .status
            .width
            .store(width, std::sync::atomic::Ordering::Release);
        state
            .session
            .status
            .height
            .store(height, std::sync::atomic::Ordering::Release);
    }
}
