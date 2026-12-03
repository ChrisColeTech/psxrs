use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::constants::actions::*;

pub fn paint(dc: HDC, client: RECT) {
    paint_scaled(dc, client, BASE_DPI as u32);
}

pub fn paint_scaled(dc: HDC, client: RECT, dpi: u32) {
    text(dc, client, dpi, HELP_TEXT);
}

pub fn text(dc: HDC, client: RECT, dpi: u32, words: &str) {
    let scale = |value| value * dpi as i32 / BASE_DPI;
    // SAFETY: dc is valid for the active paint cycle; GDI objects are restored and deleted before return.
    unsafe {
        let brush = CreateSolidBrush(PAPER);
        FillRect(dc, &client, brush);
        DeleteObject(brush);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, INK);
        let face: Vec<u16> = FONT_FACE.encode_utf16().collect();
        let font = CreateFontW(
            -scale(TEXT_SIZE),
            0,
            0,
            0,
            FONT_WEIGHT,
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
        let mut area = RECT {
            left: scale(TEXT_MARGIN),
            top: scale(TEXT_MARGIN),
            right: client.right - scale(TEXT_MARGIN),
            bottom: client.bottom - scale(TEXT_MARGIN),
        };
        let mut text: Vec<u16> = words.encode_utf16().collect();
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            text.len() as i32,
            &mut area,
            DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        DeleteObject(font);
    }
}
