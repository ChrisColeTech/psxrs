use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, DIB_RGB_COLORS, EndPaint, PAINTSTRUCT, SRCCOPY, StretchDIBits,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::services::icon::Image;

pub fn window(hwnd: HWND, image: &Image, showing_help: bool) {
    // SAFETY: painting occurs only between BeginPaint and EndPaint for this live window; buffers
    // and BITMAPINFO remain valid for the duration of StretchDIBits.
    unsafe {
        let mut painting: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut painting);
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        if showing_help {
            super::help::paint(dc, client);
        } else {
            let x = ((client.right - image.width as i32) / 2).max(0);
            let y = ((client.bottom - image.height as i32) / 2).max(0);
            let info = super::icon::bitmap_info(image);
            StretchDIBits(
                dc,
                x,
                y,
                image.width as i32,
                image.height as i32,
                0,
                0,
                image.width as i32,
                image.height as i32,
                image.bgra.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        EndPaint(hwnd, &painting);
    }
}
