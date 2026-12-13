use windows_sys::Win32::Foundation::{GetLastError, HWND, RECT, SetLastError};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, GetWindowPlacement, SWP_FRAMECHANGED, SWP_NOMOVE,
    SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPlacement, SetWindowPos,
    WINDOWPLACEMENT, WS_OVERLAPPEDWINDOW,
};

pub struct Restore {
    style: isize,
    placement: WINDOWPLACEMENT,
}

pub fn enter(hwnd: HWND) -> Result<Restore, String> {
    // SAFETY: hwnd is the live shell window and all output structures have the required sizes.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let mut placement: WINDOWPLACEMENT = std::mem::zeroed();
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd, &mut placement) == 0 {
            return Err(crate::constants::window::WINDOW_ERROR.to_string());
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Err(crate::constants::window::WINDOW_ERROR.to_string());
        }
        SetLastError(0);
        if SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW as isize)) == 0
            && GetLastError() != 0
        {
            return Err(crate::constants::window::WINDOW_ERROR.to_string());
        }
        let restore = Restore { style, placement };
        if !position(hwnd, info.rcMonitor) {
            leave(hwnd, &restore);
            return Err(crate::constants::window::WINDOW_ERROR.to_string());
        }
        Ok(restore)
    }
}

pub fn leave(hwnd: HWND, restore: &Restore) {
    // SAFETY: hwnd is live and restore was captured from this same window immediately before
    // entering fullscreen.
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_STYLE, restore.style);
        SetWindowPlacement(hwnd, &restore.placement);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        );
    }
}

unsafe fn position(hwnd: HWND, rect: RECT) -> bool {
    // SAFETY: caller supplied a live window and a monitor rectangle returned by GetMonitorInfoW.
    unsafe {
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
        ) != 0
    }
}

#[cfg(test)]
#[path = "tests/window_state.rs"]
pub(super) mod tests;
