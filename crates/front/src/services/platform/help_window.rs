use std::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{help_events, help_geometry, input_events, message_loop::State, sizing};
use crate::constants::actions as words;

pub fn toggle(parent: HWND, state: &mut State<'_>) -> String {
    if state.session.test.is_some() {
        return words::TEST_UI.to_owned();
    }
    if state.help {
        // SAFETY: help_window is this thread's owned child; close posts the completion to parent.
        unsafe { PostMessageW(state.help_window, WM_CLOSE, 0, 0) };
        return words::HELP_CLOSE.to_owned();
    }
    state.help = true;
    input_events::focus(state, false);
    if state.restore.is_some() {
        sizing::toggle(parent, state);
        state.config.fullscreen = true;
    }
    state.help_window = create(parent);
    if state.help_window.is_null() {
        closed(parent, state);
        return words::HELP_ERROR.to_owned();
    }
    // SAFETY: both windows belong to this UI thread and remain alive during these calls.
    unsafe {
        EnableWindow(parent, 0);
        ShowWindow(state.help_window, SW_SHOW);
        SetFocus(state.help_window);
    }
    words::HELP_OPEN.to_owned()
}

pub fn closed(parent: HWND, state: &mut State<'_>) {
    prepare_close(state);
    // SAFETY: parent handles the posted child-close notification on its owning thread.
    unsafe { EnableWindow(parent, 1) };
    if state.config.fullscreen && state.restore.is_none() {
        sizing::initial_fullscreen(parent, state);
    }
    // SAFETY: foreground and focus are returned only for normal interactive help. Focus messages
    // post a reconciliation rather than recursively borrowing this action's mutable State.
    unsafe {
        SetForegroundWindow(parent);
        SetFocus(parent);
    }
    input_events::reconcile(parent, state);
    if let Some(error) = state.error.take() {
        super::actions::feedback(parent, state, &format!("error: {error}"));
    }
}

pub(super) fn prepare_close(state: &mut State<'_>) {
    state.help_window = ptr::null_mut();
    state.help = false;
    // Clear before EnableWindow can restore focus. Never reset it blindly after activation.
    input_events::focus(state, false);
}

fn create(parent: HWND) -> HWND {
    let class: Vec<u16> = words::HELP_CLASS.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = words::HELP_TITLE.encode_utf16().chain([0]).collect();
    // SAFETY: strings outlive the calls; the class callback stores only a Win32 owner handle.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let descriptor = WNDCLASSW {
            lpfnWndProc: Some(help_events::procedure),
            hInstance: instance,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&descriptor);
        let dpi = GetDpiForWindow(parent).max(words::BASE_DPI as u32);
        let mut owner = std::mem::zeroed();
        if GetWindowRect(parent, &mut owner) == 0 {
            return ptr::null_mut();
        }
        let Some(rect) = help_geometry::placement(owner, dpi) else {
            return ptr::null_mut();
        };
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            help_geometry::STYLE,
            rect.left,
            rect.top,
            width,
            height,
            parent,
            ptr::null_mut(),
            instance,
            ptr::null(),
        )
    }
}
