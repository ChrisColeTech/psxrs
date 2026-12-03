use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, HDC, PAINTSTRUCT};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_END, VK_HOME, VK_NEXT, VK_PRIOR, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{help, help_geometry, help_scroll};
use crate::constants::actions as words;

fn paint(hwnd: HWND, dc: HDC) {
    // SAFETY: the caller supplied a paint/print client DC for this live help HWND.
    unsafe {
        let mut rect: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rect);
        help::render(
            dc,
            rect,
            GetDpiForWindow(hwnd),
            words::HELP_TEXT,
            help_scroll::info(hwnd).nPos,
            true,
        );
    }
}

pub unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: this registered callback receives Win32 message payloads for this owned window.
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let dc = BeginPaint(hwnd, &mut ps);
                paint(hwnd, dc);
                EndPaint(hwnd, &ps);
            }
            WM_PRINTCLIENT => paint(hwnd, w as HDC),
            // DefWindowProc paints nonclient chrome and adjusts the DC before sending our
            // WM_PRINTCLIENT. No on-screen blit or visible-region copy participates in capture.
            WM_PRINT => return DefWindowProcW(hwnd, msg, w, l),
            WM_ERASEBKGND => return 1,
            WM_SIZE => help_scroll::refresh(hwnd),
            WM_VSCROLL => help_scroll::command(hwnd, (w & 0xffff) as i32),
            WM_MOUSEWHEEL => help_scroll::wheel(hwnd, ((w >> 16) as i16) as i32),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if crate::model::actions::dismiss_help(w as u16, l & words::REPEAT_BIT != 0) {
                    DestroyWindow(hwnd);
                } else if super::input_events::is_alt_f4(msg, w) {
                    return DefWindowProcW(hwnd, msg, w, l);
                } else {
                    let scroll = match w as u16 {
                        VK_UP => Some(SB_LINEUP),
                        VK_DOWN => Some(SB_LINEDOWN),
                        VK_PRIOR => Some(SB_PAGEUP),
                        VK_NEXT => Some(SB_PAGEDOWN),
                        VK_HOME => Some(SB_TOP),
                        VK_END => Some(SB_BOTTOM),
                        _ => None,
                    };
                    if let Some(scroll) = scroll {
                        help_scroll::command(hwnd, scroll);
                    }
                }
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
            }
            WM_DESTROY => {
                PostMessageW(GetWindow(hwnd, GW_OWNER), words::HELP_CLOSED, 0, 0);
            }
            WM_DPICHANGED => {
                help_geometry::reposition(hwnd, *(l as *const RECT), (w & 0xffff) as u32);
                help_scroll::refresh(hwnd);
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    0
}
