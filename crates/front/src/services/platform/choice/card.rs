//! A single opaque image for both popup paint and compatible captures.
use crate::constants::{
    actions::{BASE_DPI, FONT_FACE},
    choice as words,
};
use crate::model::{VideoFrame, host::ChoicePrompt};
use crate::services::platform::canvas;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    pub width: i32,
    pub height: i32,
    line: i32,
    font: i32,
}

impl Layout {
    pub fn fit(width: i32, height: i32, dpi: u32, rows: usize) -> Option<Self> {
        let lines = i32::try_from(rows).ok()?.checked_add(2)?;
        let width = width.min(words::WIDTH * i32::try_from(dpi).ok()? / BASE_DPI);
        let line = (width * words::LINE / words::WIDTH).min(height / lines);
        let font = line * words::FONT / words::LINE;
        (rows > 0 && width >= words::MIN_WIDTH && font >= words::FONT / 2).then(|| Self {
            width,
            height: lines * line,
            line,
            font,
        })
    }

    pub fn draw(self, prompt: &ChoicePrompt, row: usize) -> Option<VideoFrame> {
        let mut ok = false;
        let frame = canvas::draw(self.width, self.height, |dc| {
            ok = self.paint(dc, prompt, row);
        })?;
        ok.then_some(frame)
    }

    fn paint(self, dc: HDC, prompt: &ChoicePrompt, row: usize) -> bool {
        let hint = if prompt.can_cancel {
            words::BACK
        } else {
            words::CONFIRM
        };
        let lines = std::iter::once(prompt.title.as_str())
            .chain(prompt.rows.iter().map(String::as_str))
            .chain([hint]);
        let face: Vec<_> = FONT_FACE.encode_utf16().collect();
        // SAFETY: canvas owns the DC. Restore its font before releasing our GDI object.
        unsafe {
            let font = CreateFontW(
                -self.font,
                0,
                0,
                0,
                500,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                0,
                0,
                face.as_ptr(),
            );
            if font.is_null() {
                return false;
            }
            let old = SelectObject(dc, font);
            let ok = !old.is_null()
                && SetBkMode(dc, TRANSPARENT as i32) != 0
                && lines
                    .enumerate()
                    .all(|(i, text)| self.draw_line(dc, i, text, i == row + 1));
            if !old.is_null() {
                SelectObject(dc, old);
            }
            DeleteObject(font);
            ok
        }
    }

    fn draw_line(self, dc: HDC, index: usize, text: &str, selected: bool) -> bool {
        if text.trim().is_empty() || text.chars().any(char::is_control) {
            return false;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = self.line * index as i32;
        let mut area = RECT {
            left: 0,
            top,
            right: self.width,
            bottom: top + self.line,
        };
        let (bg, fg) = if selected {
            (words::SELECTED, words::BACKGROUND)
        } else {
            (words::BACKGROUND, words::TEXT)
        };
        let flags = DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX;
        let ptr = wide.as_ptr().cast_mut();
        let len = wide.len() as i32;
        let mut bounds = area;
        // SAFETY: text is explicitly counted and unmodified. The DC and stock brush are borrowed.
        unsafe {
            SetDCBrushColor(dc, bg) != u32::MAX
                && FillRect(dc, &area, GetStockObject(DC_BRUSH)) != 0
                && SetTextColor(dc, fg) != u32::MAX
                && DrawTextW(dc, ptr, len, &mut bounds, flags | DT_CALCRECT) != 0
                && bounds.right - bounds.left <= self.width
                && bounds.bottom - bounds.top <= self.line
                && DrawTextW(dc, ptr, len, &mut area, flags) != 0
        }
    }
}
