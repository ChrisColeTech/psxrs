use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_TOP, DT_WORDBREAK, DeleteObject,
    DrawTextW, EndPaint, HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkMode,
    SetTextColor, StretchDIBits, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::services::icon::Image;

/// Space between the icon and the first text line, and the text's side margin, in pixels.
const TEXT_GAP: i32 = 24;
const TEXT_MARGIN: i32 = 36;

/// The icon centred a little above the middle, and under it the non-empty `lines` (the details,
/// then the run's state), centred and wrapped.
pub fn window(hwnd: HWND, image: &Image, showing_help: bool, lines: &[&str]) {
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
            let text: Vec<&str> = lines.iter().copied().filter(|l| !l.is_empty()).collect();
            let lift = if text.is_empty() { 0 } else { 60 };
            let x = ((client.right - image.width as i32) / 2).max(0);
            let y = ((client.bottom - image.height as i32) / 2 - lift).max(0);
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
            let area = RECT {
                left: TEXT_MARGIN,
                top: y + image.height as i32 + TEXT_GAP,
                right: client.right - TEXT_MARGIN,
                bottom: client.bottom,
            };
            draw_lines(dc, area, &text.join("\n\n"));
        }
        EndPaint(hwnd, &painting);
    }
}

fn draw_lines(dc: HDC, mut area: RECT, text: &str) {
    if text.is_empty() {
        return;
    }
    // SAFETY: dc is valid for the active paint cycle; the font is selected, used and deleted
    // before return, and the old object restored.
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x002d2d2d);
        let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
        let font = CreateFontW(
            -20,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            DEFAULT_PITCH as u32,
            face.as_ptr(),
        );
        let old = SelectObject(dc, font);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            dc,
            wide.as_mut_ptr(),
            wide.len() as i32,
            &mut area,
            DT_CENTER | DT_TOP | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        DeleteObject(font);
    }
}
