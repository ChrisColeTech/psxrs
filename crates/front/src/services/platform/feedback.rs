//! A non-activating owned result window remains visible over a fullscreen Vulkan client.
use std::ptr;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::message_loop::State;
use crate::constants::actions as words;

pub fn show(parent: HWND, state: &mut State<'_>) {
    if state.session.test.is_some() {
        return;
    }
    let class: Vec<u16> = words::FEEDBACK_CLASS.encode_utf16().chain([0]).collect();
    let text: Vec<u16> = state.feedback.encode_utf16().chain([0]).collect();
    // SAFETY: the result HWND is owned by parent, never activated, and destroyed with its owner.
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        if state.feedback_window.is_null() {
            let descriptor = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&descriptor);
            state.feedback_window = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                text.as_ptr(),
                WS_POPUP | WS_BORDER,
                0,
                0,
                0,
                0,
                parent,
                ptr::null_mut(),
                instance,
                ptr::null(),
            );
        }
        let hwnd = state.feedback_window;
        if hwnd.is_null() {
            return;
        }
        let scale = |value| value * GetDpiForWindow(parent) as i32 / words::BASE_DPI;
        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(parent, &mut rect);
        let margin = scale(words::TEXT_MARGIN);
        let width = scale(words::FEEDBACK_WIDTH).min((rect.right - rect.left - margin * 2).max(1));
        let height = scale(words::FEEDBACK_HEIGHT);
        SetWindowTextW(hwnd, text.as_ptr());
        SetWindowPos(
            hwnd,
            HWND_TOP,
            rect.left + margin,
            rect.bottom - height - margin,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        InvalidateRect(hwnd, ptr::null(), 1);
        SetTimer(hwnd, 1, words::FEEDBACK_SECONDS, None);
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Win32 owns message arguments; GDI resources are valid only within this paint cycle.
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_TIMER | WM_CLOSE => {
                KillTimer(hwnd, 1);
                ShowWindow(hwnd, SW_HIDE);
            }
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut paint);
                paint_client(hwnd, dc);
                EndPaint(hwnd, &paint);
            }
            WM_PRINTCLIENT => paint_client(hwnd, w as HDC),
            WM_PRINT => return DefWindowProcW(hwnd, msg, w, l),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    0
}

fn paint_client(hwnd: HWND, dc: HDC) {
    // SAFETY: this owned window receives a paint/print DC; text storage lives through drawing.
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rect);
        let mut text = vec![0; GetWindowTextLengthW(hwnd).max(0) as usize + 1];
        let length = GetWindowTextW(hwnd, text.as_mut_ptr(), text.len() as i32).max(0) as usize;
        super::help::text(
            dc,
            rect,
            GetDpiForWindow(hwnd),
            &String::from_utf16_lossy(&text[..length]),
        );
    }
}
