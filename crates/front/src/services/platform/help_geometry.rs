use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SM_CXVSCROLL, WS_CAPTION, WS_SYSMENU, WS_VSCROLL,
};

use crate::model::help_layout::{self, Rect};

pub const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_VSCROLL;

fn model(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

pub fn placement(anchor: RECT, dpi: u32) -> Option<RECT> {
    // SAFETY: anchor is an initialized physical-pixel rectangle. The monitor query is read-only.
    unsafe {
        let monitor = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let mut border = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if AdjustWindowRectExForDpi(&mut border, STYLE, 0, 0, dpi) == 0 {
            return None;
        }
        let outer = help_layout::preferred(
            dpi,
            // AdjustWindowRectExForDpi does not include scrollbars.
            (
                border.right - border.left + GetSystemMetricsForDpi(SM_CXVSCROLL, dpi),
                border.bottom - border.top,
            ),
        );
        let rect = help_layout::place(model(anchor), model(info.rcWork), outer);
        Some(RECT {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        })
    }
}

pub fn reposition(hwnd: HWND, anchor: RECT, dpi: u32) {
    if let Some(rect) = placement(anchor, dpi) {
        // SAFETY: hwnd is the help window on its owning thread; no activation or z-order change.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER
                    | windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOACTIVATE,
            )
        };
    }
}
