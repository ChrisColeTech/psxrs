//! A single opaque image for both popup paint and compatible captures.
use crate::constants::{
    actions::{BASE_DPI, FONT_FACE},
    choice as words,
};
use crate::model::{VideoFrame, host::ChoicePrompt};
use crate::services::platform::canvas;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;

pub(super) fn blit(frame: &VideoFrame, dc: HDC) -> bool {
    if !super::capture::valid(frame) {
        return false;
    }
    let (w, h) = (frame.width, frame.height);
    let info = canvas::info(w as i32, h as i32);
    // SAFETY: this card's top-down DIB and its description live for this synchronous copy.
    unsafe {
        SetDIBitsToDevice(
            dc,
            0,
            0,
            w,
            h,
            0,
            0,
            0,
            h,
            frame.bgra.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        ) != 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    pub width: i32,
    pub height: i32,
    line: i32,
    font: i32,
}

impl Layout {
    /// Exercise font selection, measurement and offscreen painting without creating a prompt.
    pub fn ready(width: i32, height: i32, dpi: u32) -> bool {
        let Some(layout) = Self::fit(width, height, dpi, 1) else {
            return false;
        };
        let mut ok = false;
        canvas::draw(layout.width, layout.line, |dc| {
            ok = layout.paint(dc, [words::BACK].into_iter(), 0);
        })
        .is_some()
            && ok
    }

    pub fn fit(width: i32, height: i32, dpi: u32, rows: usize) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let lines = i32::try_from(rows).ok()?.checked_add(2)?;
        let width = width.min(words::WIDTH.checked_mul(i32::try_from(dpi).ok()?)? / BASE_DPI);
        let line = (width.checked_mul(words::LINE)? / words::WIDTH).min(height / lines);
        let font = line.checked_mul(words::FONT)? / words::LINE;
        (rows > 0 && width >= words::MIN_WIDTH && font >= words::FONT / 2).then(|| Self {
            width,
            height: lines * line,
            line,
            font,
        })
    }

    pub fn draw(self, prompt: &ChoicePrompt, row: usize) -> Option<VideoFrame> {
        if row >= prompt.rows.len() {
            return None;
        }
        let hint = if prompt.can_cancel {
            words::BACK
        } else {
            words::CONFIRM
        };
        let lines = std::iter::once(prompt.title.as_str())
            .chain(prompt.rows.iter().map(String::as_str))
            .chain([hint]);
        let mut ok = false;
        let frame = canvas::draw(self.width, self.height, |dc| {
            ok = self.paint(dc, lines, row + 1);
        })?;
        ok.then_some(frame)
    }

    fn paint<'a>(self, dc: HDC, lines: impl Iterator<Item = &'a str>, selected: usize) -> bool {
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
                    .all(|(i, text)| self.draw_line(dc, i, text, i == selected));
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
