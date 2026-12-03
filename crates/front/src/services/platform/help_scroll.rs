use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetDC, InvalidateRect, ReleaseDC};
use windows_sys::Win32::UI::Controls::SetScrollInfo;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::constants::actions::{HELP_TEXT, TEXT_SIZE, WHEEL_LINES, WHEEL_UNITS};
use crate::model::help_layout::{Scroll, scaled};

pub fn info(hwnd: HWND) -> SCROLLINFO {
    // SAFETY: a plain query on the help window's native scrollbar.
    unsafe {
        let mut info: SCROLLINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SCROLLINFO>() as u32;
        info.fMask = SIF_ALL;
        GetScrollInfo(hwnd, SB_VERT, &mut info);
        info
    }
}

pub fn refresh(hwnd: HWND) {
    // SAFETY: hwnd is live on its window thread, DC is acquired and released within this call.
    unsafe {
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        let dc = GetDC(hwnd);
        if dc.is_null() {
            return;
        }
        let extent = super::help::render(dc, client, GetDpiForWindow(hwnd), HELP_TEXT, 0, false);
        ReleaseDC(hwnd, dc);
        let scroll = Scroll::new(extent, client.bottom, info(hwnd).nPos);
        set(hwnd, scroll);
    }
}

fn set(hwnd: HWND, scroll: Scroll) {
    let info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE | SIF_POS | SIF_DISABLENOSCROLL,
        nMin: 0,
        nMax: scroll.extent - 1,
        nPage: scroll.page as u32,
        nPos: scroll.position,
        nTrackPos: 0,
    };
    // SAFETY: only this owned window's scrollbar/paint area changes; the content is immutable.
    unsafe {
        SetScrollInfo(hwnd, SB_VERT, &info, 1);
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

pub fn command(hwnd: HWND, command: i32) {
    let info = info(hwnd);
    let scroll = Scroll::new(info.nMax + 1, info.nPage as i32, info.nPos);
    // SAFETY: dpi query for this live help HWND.
    let line = scaled(TEXT_SIZE, unsafe { GetDpiForWindow(hwnd) });
    let next = match command {
        SB_LINEUP => scroll.moved(-line),
        SB_LINEDOWN => scroll.moved(line),
        SB_PAGEUP => scroll.moved(-(scroll.page - line).max(line)),
        SB_PAGEDOWN => scroll.moved((scroll.page - line).max(line)),
        SB_TOP => Scroll::new(scroll.extent, scroll.page, 0),
        SB_BOTTOM => scroll.end(),
        SB_THUMBPOSITION | SB_THUMBTRACK => Scroll::new(scroll.extent, scroll.page, info.nTrackPos),
        _ => return,
    };
    set(hwnd, next);
}

pub fn wheel(hwnd: HWND, delta: i32) {
    let info = info(hwnd);
    let scroll = Scroll::new(info.nMax + 1, info.nPage as i32, info.nPos);
    // SAFETY: dpi query for this live help HWND. Fractional wheel deltas move proportional pixels.
    let line = scaled(TEXT_SIZE, unsafe { GetDpiForWindow(hwnd) });
    set(
        hwnd,
        scroll.moved(-delta * line * WHEEL_LINES / WHEEL_UNITS),
    );
}
