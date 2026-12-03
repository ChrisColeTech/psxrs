use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{message_loop::State, presses, sizing};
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
    presses::shield(state, false, true);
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
    state.help_window = ptr::null_mut();
    state.help = false;
    // SAFETY: parent handles the posted child-close notification on its owning thread.
    unsafe { EnableWindow(parent, 1) };
    if state.config.fullscreen && state.restore.is_none() {
        sizing::initial_fullscreen(parent, state);
    }
    presses::shield(state, false, false);
    // SAFETY: foreground and focus are returned only for normal interactive help.
    unsafe {
        SetForegroundWindow(parent);
        SetFocus(parent);
    }
}

fn create(parent: HWND) -> HWND {
    let class: Vec<u16> = words::HELP_CLASS.encode_utf16().chain([0]).collect();
    let title: Vec<u16> = words::HELP_TITLE.encode_utf16().chain([0]).collect();
    // SAFETY: strings outlive the calls; the class callback stores only a Win32 owner handle.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let descriptor = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&descriptor);
        let dpi = GetDpiForWindow(parent).max(words::BASE_DPI as u32);
        let scale = |value| value * dpi as i32 / words::BASE_DPI;
        let style = WS_CAPTION | WS_SYSMENU;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: scale(words::HELP_WIDTH),
            bottom: scale(words::HELP_HEIGHT),
        };
        AdjustWindowRectExForDpi(&mut rect, style, 0, 0, dpi);
        let mut owner = std::mem::zeroed();
        GetWindowRect(parent, &mut owner);
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            style,
            owner.left + (owner.right - owner.left - width) / 2,
            owner.top + (owner.bottom - owner.top - height) / 2,
            width,
            height,
            parent,
            ptr::null_mut(),
            instance,
            ptr::null(),
        )
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: this is the registered procedure; all handles and message payloads come from Win32.
    unsafe {
        match msg {
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect = std::mem::zeroed();
                GetClientRect(hwnd, &mut rect);
                super::help::paint_scaled(dc, rect, GetDpiForWindow(hwnd));
                EndPaint(hwnd, &paint);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if crate::model::actions::dismiss_help(w as u16, l & words::REPEAT_BIT != 0) {
                    DestroyWindow(hwnd);
                } else if super::input_events::is_alt_f4(msg, w) {
                    return DefWindowProcW(hwnd, msg, w, l);
                }
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
            }
            WM_DESTROY => {
                PostMessageW(GetWindow(hwnd, GW_OWNER), words::HELP_CLOSED, 0, 0);
            }
            WM_DPICHANGED => {
                let rect = &*(l as *const RECT);
                SetWindowPos(
                    hwnd,
                    ptr::null_mut(),
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    0
}
