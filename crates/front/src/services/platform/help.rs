use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

use crate::constants::actions::*;

pub fn paint(dc: HDC, client: RECT) {
    paint_scaled(dc, client, BASE_DPI as u32);
}

#[cfg(test)]
#[path = "tests/help.rs"]
mod tests;

pub fn paint_scaled(dc: HDC, client: RECT, dpi: u32) {
    text(dc, client, dpi, HELP_TEXT);
}

pub fn text(dc: HDC, client: RECT, dpi: u32, words: &str) {
    render(dc, client, dpi, words, 0, true);
}

/// Measured and painted with the same readable font and wrap width for screen and WM_PRINTCLIENT.
pub fn render(dc: HDC, client: RECT, dpi: u32, words: &str, offset: i32, paint: bool) -> i32 {
    let scale = |value| crate::model::help_layout::scaled(value, dpi);
    // SAFETY: dc is valid for the active paint cycle; GDI objects are restored and deleted before return.
    unsafe {
        let saved = SaveDC(dc);
        IntersectClipRect(dc, client.left, client.top, client.right, client.bottom);
        if paint {
            let brush = CreateSolidBrush(PAPER);
            FillRect(dc, &client, brush);
            DeleteObject(brush);
        }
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
            bottom: scale(TEXT_MARGIN),
        };
        let mut text: Vec<u16> = words.encode_utf16().collect();
        let flags = DT_LEFT | DT_TOP | DT_WORDBREAK | DT_NOPREFIX;
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            text.len() as i32,
            &mut area,
            flags | DT_CALCRECT,
        );
        let extent = area.bottom + scale(TEXT_MARGIN);
        if paint {
            area.top -= offset;
            area.bottom -= offset;
            DrawTextW(dc, text.as_mut_ptr(), text.len() as i32, &mut area, flags);
        }
        SelectObject(dc, old);
        DeleteObject(font);
        RestoreDC(dc, saved);
        extent
    }
}
